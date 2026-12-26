//! Precomputed light transport for the live world lane (r_rcTransport,
//! prototype). Same technique as Enlighten and Rasmus Barr's "Real-Time Global
//! Illumination": BSP surfaces become patches, and every receiver stores form
//! factors to the patches and sky directions it sees, traced once per map.
//! After that a lighting change relights the patches, bounces light between
//! them and sums the stored factors, so an unchanged scene costs nothing and
//! results carry no per-frame noise. Moving effect lights stay on the surfel
//! lane (hybrid.rs). Only static BSP geometry takes part.
use super::{
    emitters::Emitter,
    static_scene::StaticScene,
    trace::{self, Sources, Tracer},
    transport,
};
use crate::renderer::{
    lighting::{ray_tracing::RayTracedShadowResources, surfel_gi::live::RcLamp},
    screen_slang::{buffer, compose},
    world::shader_input::prepare_capsule_stage,
};
use bytemuck::{Pod, Zeroable};
use wgpu::{BufferBindingType, util::DeviceExt};

const TRACE_SLANG: &str = concat!(
    include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/lighting/rc_trace_bake_cached_generated.slang")),
    "\n",
    include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/lighting/live_transport_trace.slang")),
);
const SUM_SLANG: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/lighting/live_transport.slang"));

const SKY_BINS: u32 = 32;
/// Stored factors per item and the rays that find them.
const PATCH_LINKS: [u32; 2] = [64, 512];
const PAGE_LINKS: [u32; 2] = [128, 512];
const PROBE_LINKS: [u32; 2] = [24, 256];
/// Bound for one receiver set's factors; larger maps keep fewer per receiver.
const LINK_BYTES: u64 = 128 * 1024 * 1024;
/// Factor rays per frame while a map's transport is built.
const BUILD_RAYS: u32 = 1 << 19;
/// Shadow rays per patch: a moving sun, and the lamps (up to 4 rays each). At
/// most 16: tl_links marks that many points of a patch as open or buried.
const SUN_TAPS: u32 = 8;
const LAMP_TAPS: u32 = 16;
/// Factors summed per frame.
const GATHER_LINKS: u32 = 1 << 23;
const GROUPS_PER_DISPATCH: u32 = 65_535;

const SCENE_BINDINGS: [u32; 12] = [0, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];
const TRACE_BINDINGS: [u32; 6] = [11, 19, 20, 21, 22, 23];
const SOLVE_BINDINGS: [u32; 4] = [0, 1, 3, 6];
const PAGE_BINDINGS: [u32; 5] = [0, 1, 2, 3, 4];
const VOLUME_BINDINGS: [u32; 5] = [0, 1, 2, 3, 5];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    range: [u32; 4],
    info: [u32; 4],
    settings: [f32; 4],
    sun: [f32; 4],
}

struct Pipelines {
    scene: wgpu::BindGroupLayout,
    trace: wgpu::BindGroupLayout,
    links: wgpu::ComputePipeline,
    albedo: wgpu::ComputePipeline,
    inject: wgpu::ComputePipeline,
    sky: wgpu::ComputePipeline,
    solve: wgpu::ComputePipeline,
    page: wgpu::ComputePipeline,
    volume: wgpu::ComputePipeline,
}

fn group_layout(device: &wgpu::Device, entries: &[(u32, wgpu::BindingType)]) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = entries
        .iter()
        .map(|&(binding, ty)| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Live GI transport"), entries: &entries })
}
/// There is no WGSL twin: without the Slang compiler the caller keeps surfels.
fn pipeline(device: &wgpu::Device, source: &str, entry: &str, workgroup: u32, layouts: &[Option<&wgpu::BindGroupLayout>], groups: &[&[u32]]) -> Result<wgpu::ComputePipeline, String> {
    let module = prepare_capsule_stage(device, source, entry, crate::slang_runtime::Stage::Compute, &Default::default(), groups, (workgroup, 1, 1))?;
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(entry), bind_group_layouts: layouts, immediate_size: 0 });
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: Some(&layout),
        module: &module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: crate::pipeline_cache::get().as_ref(),
    });
    match crate::renderer::block_on(scope.pop()) {
        Some(error) => Err(format!("{entry}: {error}")),
        None => Ok(pipeline),
    }
}
impl Pipelines {
    fn new(device: &wgpu::Device) -> Result<Self, String> {
        let read = buffer(BufferBindingType::Storage { read_only: true });
        let write = buffer(BufferBindingType::Storage { read_only: false });
        let uniform = buffer(BufferBindingType::Uniform);
        let image = |view_dimension| wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: wgpu::TextureFormat::Rgba16Float,
            view_dimension,
        };
        let scene = SCENE_BINDINGS.map(|binding| (binding, match binding {
            0 => uniform,
            3 => wgpu::BindingType::AccelerationStructure { vertex_return: false },
            12 => wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            _ => read,
        }));
        let scene = group_layout(device, &scene);
        let trace = group_layout(device, &[(11, read), (19, uniform), (20, read), (21, write), (22, write), (23, write)]);
        let rays = compose(TRACE_SLANG);
        let traced = |entry, workgroup| pipeline(device, &rays, entry, workgroup, &[Some(&scene), Some(&trace)], &[&SCENE_BINDINGS, &TRACE_BINDINGS]);
        let sums = compose(SUM_SLANG);
        let solve = group_layout(device, &[(0, uniform), (1, read), (3, write), (6, read)]);
        let page = group_layout(device, &[(0, uniform), (1, read), (2, read), (3, write), (4, image(wgpu::TextureViewDimension::D2Array))]);
        let volume = group_layout(device, &[(0, uniform), (1, read), (2, read), (3, write), (5, image(wgpu::TextureViewDimension::D3))]);
        let summed = |entry, layout: &wgpu::BindGroupLayout, bindings: &[u32]| pipeline(device, &sums, entry, 64, &[Some(layout)], &[bindings]);
        Ok(Self {
            links: traced("tl_links", 32)?,
            albedo: traced("tl_albedo", 64)?,
            inject: traced("tl_inject", 64)?,
            sky: traced("tl_sky", 32)?,
            solve: summed("tl_solve", &solve, &SOLVE_BINDINGS)?,
            page: summed("tl_gather_page", &page, &PAGE_BINDINGS)?,
            volume: summed("tl_gather_volume", &volume, &VOLUME_BINDINGS)?,
            scene,
            trace,
        })
    }
}

fn storage(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false })
}
fn uniform(device: &wgpu::Device, params: &Params) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Live GI transport params"),
        contents: bytemuck::bytes_of(params),
        usage: wgpu::BufferUsages::UNIFORM,
    })
}
fn entry(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: buffer.as_entire_binding() }
}

/// Where a receiver set writes. Records are atlas.rs luxels: position, layer,
/// normal, x | y << 16; an ambient cube face is one record (probe grids).
#[derive(Clone, Copy, PartialEq)]
pub(in crate::renderer) enum Output { Page, Grid, Entity }
pub(in crate::renderer) struct Targets<'a> {
    pub page: &'a wgpu::TextureView,
    pub grid: Option<&'a wgpu::TextureView>,
    pub entity: Option<&'a wgpu::TextureView>,
}
struct Set {
    output: Option<Output>,
    receivers: Option<wgpu::Buffer>,
    links: wgpu::Buffer,
    count: u32,
    capacity: u32,
    rays: u32,
    built: u32,
}
impl Set {
    fn new(device: &wgpu::Device, output: Option<Output>, receivers: Option<&[[f32; 8]]>, count: u32, quality: [u32; 2]) -> Result<Self, String> {
        let limits = device.limits();
        let bytes = LINK_BYTES.min(u64::from(limits.max_storage_buffer_binding_size)).min(limits.max_buffer_size);
        let capacity = quality[0].min((bytes / (u64::from(count) * 4)) as u32);
        if capacity < 8 { return Err(format!("{count} transport receivers exceed the storage budget")); }
        Ok(Self {
            output,
            receivers: receivers.map(|records| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Live GI transport receivers"),
                contents: bytemuck::cast_slice(records),
                usage: wgpu::BufferUsages::STORAGE,
            })),
            links: storage(device, "Live GI form factors", u64::from(count) * u64::from(capacity) * 4),
            count,
            capacity,
            rays: quality[1],
            built: 0,
        })
    }
}

/// Everything a solution depends on. Held for a whole cycle, so a light that
/// changes every frame still completes cycles instead of restarting them.
#[derive(Clone)]
struct Lighting {
    sources: Sources,
    lamps: Vec<Emitter>,
    lamp_key: u64,
    sun: [f32; 4],
    sun_color: [f32; 4],
    sky_key: u64,
}
impl Lighting {
    fn new(sources: Sources, lamps: &[RcLamp], sky_key: u64) -> Self {
        let pi = std::f32::consts::PI;
        let mut sources = sources;
        let (sun, sun_color) = if sources.flags & trace::SUN_BOUNCE != 0 {
            (sources.sun_direction, sources.sun_irradiance)
        } else if sources.flags & trace::MOON_BOUNCE != 0 {
            (sources.moon_direction, sources.moon_irradiance)
        } else {
            ([0.0; 4], [0.0; 4])
        };
        sources.flags &= trace::SUN_BOUNCE | trace::MOON_BOUNCE | trace::SKY;
        sources.camera_pos_time = [0.0; 4];
        let mut lamps: Vec<_> = lamps.iter().map(|lamp| Emitter {
            start_radius: [lamp.position[0], lamp.position[1], lamp.position[2], lamp.radius.max(1.0)],
            end_pad: {
                let n = glam::Vec3::from_slice(&lamp.emitter[..3]).normalize_or_zero();
                [n.x, n.y, n.z, lamp.emitter[3]]
            },
            radiance: [lamp.bake_rgb[0] * pi, lamp.bake_rgb[1] * pi, lamp.bake_rgb[2] * pi, lamp.bake_spread],
            quad: lamp.bake_quad.map_or([0.0; 4], |q| [q.axis_x[0], q.axis_x[1], q.axis_x[2], q.half_y]),
        }).collect();
        lamps.sort_unstable_by(|a, b| bytemuck::bytes_of(a).cmp(bytemuck::bytes_of(b)));
        if !lamps.is_empty() { sources.flags |= trace::MAP_LAMPS; }
        let lamp_key = super::cached_world::hash_bytes(0xcbf2_9ce4_8422_2325, bytemuck::cast_slice(&lamps));
        Self { sources, lamps, lamp_key, sun, sun_color, sky_key }
    }
    fn same(&self, other: &Self) -> bool {
        self.lamp_key == other.lamp_key && self.sun == other.sun && self.sun_color == other.sun_color
            && self.sky_key == other.sky_key && self.sources.sky_gain == other.sources.sky_gain
            && self.sources.flags == other.sources.flags
    }
}

#[derive(Clone, Copy)]
enum Stage {
    Idle,
    Lamps(u32),
    Sun(u32),
    Solve(u32),
    Gather { set: usize, next: u32 },
    Publish(usize),
}

pub(in crate::renderer) struct LiveTransport {
    tracer: Tracer,
    pipelines: Pipelines,
    meta: wgpu::Buffer,
    light: wgpu::Buffer,
    radiosity: wgpu::Buffer,
    /// Patches first, then the receiver sets in the order they become visible.
    sets: Vec<Set>,
    stage: Stage,
    current: Option<Lighting>,
    shown: Option<Lighting>,
    /// Receiver sets covered by the running and by the shown solution.
    solving_sets: usize,
    shown_sets: usize,
    lamp_key: Option<u64>,
    sun: Option<[f32; 4]>,
    frames: u32,
}
impl LiveTransport {
    pub(in crate::renderer) fn new(device: &wgpu::Device, scene: &StaticScene) -> Result<Self, String> {
        let limits = device.limits();
        if limits.max_storage_buffers_per_shader_stage < 14 || limits.max_bindings_per_bind_group < 24 {
            return Err("live transport needs 14 storage buffers and 24 bindings".into());
        }
        let spacing = crate::renderer::world_gi_sampling_quality()[1];
        let (meta, nodes, spacing) = transport::layout(scene, &scene.transport_vertices, transport::MAX_NODES, spacing)?;
        let pipelines = Pipelines::new(device)?;
        let patches = Set::new(device, None, None, nodes, PATCH_LINKS)?;
        eprintln!("[GI transport] {nodes} patches at {spacing:.0} units");
        Ok(Self {
            tracer: Tracer::new(device)?,
            pipelines,
            meta: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Live GI surface patches"),
                contents: bytemuck::cast_slice(&meta),
                usage: wgpu::BufferUsages::STORAGE,
            }),
            light: storage(device, "Live GI patch light", u64::from(nodes) * 48),
            radiosity: storage(device, "Live GI patch radiosity", u64::from(nodes + SKY_BINS) * 16),
            sets: vec![patches],
            stage: Stage::Idle,
            current: None,
            shown: None,
            solving_sets: 0,
            shown_sets: 0,
            lamp_key: None,
            sun: None,
            frames: 0,
        })
    }
    pub(in crate::renderer) fn add_receivers(&mut self, device: &wgpu::Device, output: Output, records: &[[f32; 8]]) -> Result<(), String> {
        if records.is_empty() { return Ok(()); }
        let count = u32::try_from(records.len()).map_err(|_| "too many transport receivers")?;
        let quality = if output == Output::Page { PAGE_LINKS } else { PROBE_LINKS };
        self.sets.push(Set::new(device, Some(output), Some(records), count, quality)?);
        Ok(())
    }
    pub(in crate::renderer) fn bytes(&self) -> u64 {
        self.meta.size() + self.light.size() + self.radiosity.size()
            + self.sets.iter().map(|set| set.links.size() + set.receivers.as_ref().map_or(0, wgpu::Buffer::size)).sum::<u64>()
    }
    fn nodes(&self) -> u32 { self.sets[0].count }

    fn traced(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, scene: &wgpu::BindGroup, pipeline: &wgpu::ComputePipeline,
        set: &Set, params: &Params, groups: u32) {
        let params = uniform(device, params);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Live GI transport rays"),
            layout: &self.pipelines.trace,
            entries: &[
                entry(11, &self.meta),
                entry(19, &params),
                entry(20, set.receivers.as_ref().unwrap_or(&self.meta)),
                entry(21, &set.links),
                entry(22, &self.light),
                entry(23, &self.radiosity),
            ],
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Live GI transport rays"), timestamp_writes: None });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, scene, &[]);
        pass.set_bind_group(1, &group, &[]);
        pass.dispatch_workgroups(groups, 1, 1);
    }
    fn summed(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, pipeline: &wgpu::ComputePipeline,
        links: &wgpu::Buffer, params: &Params, extra: &[wgpu::BindGroupEntry<'_>]) {
        let count = params.range[1];
        let params = uniform(device, params);
        let mut entries = vec![entry(0, &params), entry(1, links), entry(3, &self.radiosity)];
        entries.extend_from_slice(extra);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Live GI transport sum"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Live GI transport sum"), timestamp_writes: None });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(count.div_ceil(64), 1, 1);
    }

    /// One frame of work. Returns the pages to publish: `publish(chunk)` fills
    /// and shows one atlas chunk and says whether it was the last.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn record(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        scene: &StaticScene, rt: &RayTracedShadowResources, sky: &wgpu::TextureView, sky_key: u64,
        sources: Sources, lamps: &[RcLamp], ray_budget: u32, targets: &Targets<'_>,
        publish: &mut dyn FnMut(&mut wgpu::CommandEncoder, usize) -> bool,
        timer: &mut dyn FnMut(&mut wgpu::CommandEncoder, u8, bool)) -> Result<(), String> {
        self.frames += 1;
        timer(encoder, 1, false);
        let traced = self.record_rays(device, encoder, scene, rt, sky, sky_key, sources, lamps, ray_budget);
        timer(encoder, 1, true);
        traced?;
        timer(encoder, 4, false);
        self.record_sums(device, encoder, targets, publish);
        timer(encoder, 4, true);
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn record_rays(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, scene: &StaticScene, rt: &RayTracedShadowResources,
        sky: &wgpu::TextureView, sky_key: u64, sources: Sources, lamps: &[RcLamp], ray_budget: u32) -> Result<(), String> {
        let wanted = Lighting::new(sources, lamps, sky_key);
        let built = self.sets.iter().take_while(|set| set.built == set.count).count();
        if matches!(self.stage, Stage::Idle) && built > 1
            && (built != self.shown_sets || self.shown.as_ref().is_none_or(|shown| !shown.same(&wanted))) {
            self.solving_sets = built;
            self.current = Some(wanted.clone());
            self.stage = Stage::Lamps(0);
        }
        // Skip what a stored result still covers.
        if let Some(current) = &self.current {
            if matches!(self.stage, Stage::Lamps(_)) && self.lamp_key == Some(current.lamp_key) { self.stage = Stage::Sun(0); }
            if matches!(self.stage, Stage::Sun(0)) && self.sun == Some(current.sun) { self.stage = Stage::Solve(0); }
        }
        let solving = matches!(self.stage, Stage::Lamps(_) | Stage::Sun(_) | Stage::Solve(0));
        if built == self.sets.len() && !solving { return Ok(()); }

        let lighting = self.current.clone().unwrap_or(wanted);
        let group = self.tracer.live_scene(device, scene, rt, sky, lighting.sources, &lighting.lamps, lighting.lamp_key, &self.pipelines.scene, &SCENE_BINDINGS)?;
        let nodes = self.nodes();
        let params = |set: &Set, first, count, rays, light| Params {
            range: [first, count, set.capacity, rays],
            info: [u32::from(set.receivers.is_some()), nodes, light, 0],
            settings: [lighting.sources.surface_bias, lighting.sources.sky_trace_distance, 0.0, 0.0],
            sun: lighting.sun,
        };
        if let Some(set) = self.sets.get(built) {
            let first = set.built;
            let count = (BUILD_RAYS / set.rays).min(set.count - first);
            self.traced(device, encoder, &group, &self.pipelines.links, set, &params(set, first, count, set.rays, 0), count.div_ceil(32));
            if set.receivers.is_none() && first == 0 {
                self.traced(device, encoder, &group, &self.pipelines.albedo, set, &params(set, 0, nodes, 0, 0), nodes.div_ceil(64));
            }
            self.sets[built].built += count;
            if built + 1 == self.sets.len() && self.sets[built].built == self.sets[built].count {
                eprintln!("[GI transport] form factors complete after {} frames", self.frames);
            }
        }
        // The first solution of a map does not wait for the live ray budget.
        let budget = if self.shown.is_none() { ray_budget.max(BUILD_RAYS) } else { ray_budget };
        let patches = &self.sets[0];
        match self.stage {
            Stage::Lamps(first) => {
                let count = (budget / (LAMP_TAPS * 4)).max(64).min(nodes - first);
                self.traced(device, encoder, &group, &self.pipelines.inject, patches, &params(patches, first, count, LAMP_TAPS, 2), count.div_ceil(64));
                self.lamp_key = None;
                self.stage = Stage::Lamps(first + count);
                if first + count == nodes { self.lamp_key = Some(lighting.lamp_key); self.stage = Stage::Sun(0); }
            }
            Stage::Sun(first) => {
                let count = (budget / SUN_TAPS).max(64).min(nodes - first);
                self.traced(device, encoder, &group, &self.pipelines.inject, patches, &params(patches, first, count, SUN_TAPS, 1), count.div_ceil(64));
                self.sun = None;
                self.stage = Stage::Sun(first + count);
                if first + count == nodes { self.sun = Some(lighting.sun); self.stage = Stage::Solve(0); }
            }
            _ => {}
        }
        // record_sums starts the solve in this same frame.
        if matches!(self.stage, Stage::Solve(0)) {
            let patches = &self.sets[0];
            self.traced(device, encoder, &group, &self.pipelines.sky, patches, &params(patches, 0, 0, 0, 0), 1);
        }
        Ok(())
    }
    fn record_sums(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, targets: &Targets<'_>,
        publish: &mut dyn FnMut(&mut wgpu::CommandEncoder, usize) -> bool) {
        let Some(lighting) = &self.current else { return };
        let nodes = self.nodes();
        let bounces = crate::renderer::world_gi_bounces().clamp(2, 8);
        self.stage = match self.stage {
            Stage::Solve(iteration) => {
                // The sky bins this reads are written by record_rays in the
                // same frame, earlier in this encoder.
                let patches = &self.sets[0];
                self.summed(device, encoder, &self.pipelines.solve, &patches.links, &Params {
                    range: [0, nodes, patches.capacity, iteration],
                    info: [0, nodes, 1 - (iteration & 1), 0],
                    settings: [0.0; 4],
                    sun: lighting.sun_color,
                }, &[entry(6, &self.light)]);
                if iteration + 1 < bounces { Stage::Solve(iteration + 1) } else { Stage::Gather { set: 1, next: 0 } }
            }
            Stage::Gather { set: index, next } => {
                let set = &self.sets[index];
                let count = (GATHER_LINKS / set.capacity).min(GROUPS_PER_DISPATCH * 64).min(set.count - next);
                // The BSP receiver applies Lambert's 1/pi; the model probes
                // hold irradiance / pi (entity_probes.wgsl).
                let pi = std::f32::consts::PI;
                let target = match set.output.expect("receiver set") {
                    Output::Page => Some((&self.pipelines.page, 4, targets.page, pi)),
                    Output::Grid => targets.grid.map(|view| (&self.pipelines.volume, 5, view, pi)),
                    Output::Entity => targets.entity.map(|view| (&self.pipelines.volume, 5, view, 1.0)),
                };
                if let Some((pipeline, binding, view, scale)) = target {
                    self.summed(device, encoder, pipeline, &set.links, &Params {
                        range: [next, count, set.capacity, 0],
                        info: [1, nodes, (bounces - 1) & 1, 0],
                        settings: [0.0, 0.0, scale, 0.0],
                        sun: [0.0; 4],
                    }, &[
                        entry(2, set.receivers.as_ref().expect("receiver set")),
                        wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) },
                    ]);
                }
                if next + count < set.count { Stage::Gather { set: index, next: next + count } }
                else if index + 1 < self.solving_sets { Stage::Gather { set: index + 1, next: 0 } }
                else { Stage::Publish(0) }
            }
            Stage::Publish(chunk) => {
                if publish(encoder, chunk) {
                    if self.shown.is_none() { eprintln!("[GI transport] first light after {} frames, {} lamps", self.frames, lighting.lamps.len()); }
                    self.shown = self.current.take();
                    self.shown_sets = self.solving_sets;
                    Stage::Idle
                } else { Stage::Publish(chunk + 1) }
            }
            other => other,
        };
    }
}
