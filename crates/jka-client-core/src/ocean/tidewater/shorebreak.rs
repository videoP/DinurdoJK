//! Tidewater ShoreBreak. The BSP bed and contour follow one camera pool. No GPU
//! readback or synchronous terrain solve, and no shore resources on open water.
pub mod replay;
pub mod whitewater;
use super::super::{upstream_coast::Source, OceanSurface};
use super::shoreline::{BreakZone, Coast, CoastPoint, Patch, CELL, LIMIT, SIZE};
use super::*;
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use std::sync::Arc;
use wgpu::BindingResource::TextureView as V;
use wgpu::BufferUsages as U;
use whitewater::{Spray, SprayPrograms};

/// The break band's reach follows the patch cells in the same buffer:
/// (shoreward, seaward, 0, 0) metres (cdlodBreakLevels in the water shader).
const ZONE_BYTES: usize = 16;
// BreakHistory in tw_breaker.slang, two raw and two filtered float4 records.
const HISTORY_STRIDE: usize = 64;

pub(super) struct Field {
    pub sky: wgpu::Buffer,
    pub view: wgpu::TextureView,
    pub surface: wgpu::TextureView,
    pub foam: [wgpu::TextureView; 2],
    pub wet: [wgpu::TextureView; 2],
    pub lace: [wgpu::TextureView; 2],
    pub cells: wgpu::Buffer,
    pub slices: wgpu::Buffer,
    pub params: wgpu::Buffer,
}
fn buffer(device: &wgpu::Device, label: &'static str, size: usize, usage: U) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size as u64,
        usage: usage | U::COPY_DST,
        mapped_at_creation: false,
    })
}
fn texture(device: &wgpu::Device, size: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("ShoreBreak field"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}
impl Field {
    pub fn new(device: &wgpu::Device, size: u32) -> Self {
        use wgpu::util::DeviceExt;
        const SKY: [[f32; 4]; 256] = include!("shorebreak/sky_lut.in");
        Self {
            sky: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ShoreBreak Explore sky profile"),
                contents: bytemuck::cast_slice(&SKY),
                usage: U::UNIFORM,
            }),
            view: texture(device, size),
            surface: texture(device, size),
            foam: std::array::from_fn(|_| texture(device, size)),
            wet: std::array::from_fn(|_| texture(device, size)),
            lace: std::array::from_fn(|_| texture(device, size)),
            cells: buffer(
                device,
                "ShoreBreak bed",
                size as usize * size as usize * 16 + if size == 1 { 0 } else { ZONE_BYTES },
                U::STORAGE,
            ),
            slices: buffer(
                device,
                "ShoreBreak profiles",
                if size == 1 { 48 } else { LIMIT * 48 },
                U::STORAGE,
            ),
            params: buffer(device, "ShoreBreak grid", 64, U::UNIFORM),
        }
    }
}

struct Programs {
    back_water: wgpu::RenderPipeline,
    back_lip: wgpu::RenderPipeline,
    spray: SprayPrograms,
    crest: Kernel,
    swash: Kernel,
    foam: Kernel,
    draw: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}
impl Programs {
    fn build(
        device: &wgpu::Device,
        frame: &wgpu::BindGroupLayout,
        water: &wgpu::BindGroupLayout,
        draw_layout: &wgpu::BindGroupLayout,
        samples: u32,
        format: wgpu::TextureFormat,
    ) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let crest = kernel(
            device,
            frame,
            "ShoreBreak track FFT",
            source!("ShoreBreak__Crests"),
            &[
                (0, Uniform),
                (1, TextureArray),
                (2, Uniform),
                (3, ReadStorage),
                (4, ReadStorage),
                (5, Storage),
                (6, Storage),
            ],
            (64, 1, 1),
        )?;
        let swash = kernel(
            device,
            frame,
            "ShoreBreak wet/dry flow",
            source!("ShoreBreak__Swash"),
            &[
                (0, Uniform),
                (1, ReadStorage),
                (2, ReadStorage),
                (3, Texture),
                (4, Store2D),
                (5, Texture),
                (6, Store2D),
            ],
            (8, 8, 1),
        )?;
        let foam = kernel(
            device,
            frame,
            "ShoreBreak aeration and lace",
            source!("ShoreBreak__Foam"),
            &[
                (0, Uniform),
                (1, ReadStorage),
                (2, ReadStorage),
                (3, Texture),
                (4, Texture),
                (5, Texture),
                (6, Store2D),
                (7, Store2D),
                (8, Store2D),
                (9, Store2D),
            ],
            (8, 8, 1),
        )?;
        let src = source!("ShoreBreak__Whitewater");
        let groups: &[&[u32]] = &[&GROUP0, &[0, 1, 2, 3]];
        let vs = stage(device, src, "vs", Stage::Vertex, groups, (1, 1, 1))?;
        let fs = stage(device, src, "fs", Stage::Fragment, groups, (1, 1, 1))?;
        let layout = group1_layout(
            device,
            "ShoreBreak whitewater",
            &[
                (0, Uniform),
                (1, ReadStorage),
                (2, ReadStorage),
                (3, Texture),
            ],
            wgpu::ShaderStages::VERTEX_FRAGMENT,
        );
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ShoreBreak"),
            bind_group_layouts: &[Some(frame), Some(&layout)],
            immediate_size: 0,
        });
        let draw = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ShoreBreak lip and spray"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &vs,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &fs,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        });
        // BackSide in WaterSurface and LipRibbon. A single depth attachment
        // selects the closest exit across both meshes before either is shaded.
        let back = |label: &'static str,
                    layout: &wgpu::PipelineLayout,
                    vs: &wgpu::ShaderModule,
                    fs: &wgpu::ShaderModule,
                    buffers: &[Option<wgpu::VertexBufferLayout<'_>>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: vs,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers,
                },
                fragment: Some(wgpu::FragmentState {
                    module: fs,
                    entry_point: Some("fs_back"),
                    compilation_options: Default::default(),
                    targets: &[],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Front),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: crate::pipeline_cache::get().as_ref(),
            })
        };
        let exit_fs = stage(device, src, "fs_back", Stage::Fragment, groups, (1, 1, 1))?;
        let back_lip = back("ShoreBreak lip exit", &pipeline_layout, &vs, &exit_fs, &[]);
        let exit_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ShoreBreak water exit"),
            bind_group_layouts: &[Some(frame), Some(water), Some(draw_layout)],
            immediate_size: 0,
        });
        let water_src = source!("WaterMaterial__depthFull");
        let ids: Vec<_> = WATER.iter().map(|entry| entry.0).collect();
        let water_groups: &[&[u32]] = &[&GROUP0, &ids, &[0, 1]];
        let wvs = stage(
            device,
            water_src,
            "vs",
            Stage::Vertex,
            water_groups,
            (1, 1, 1),
        )?;
        let wfs = stage(
            device,
            water_src,
            "fs_back",
            Stage::Fragment,
            water_groups,
            (1, 1, 1),
        )?;
        let back_water = back(
            "ShoreBreak water exit",
            &exit_layout,
            &wvs,
            &wfs,
            &water_buffers(),
        );
        let spray = SprayPrograms::new(device, frame, samples, format)?;
        if let Some(e) = futures_lite::future::block_on(scope.pop()) {
            return Err(e.to_string());
        }
        Ok(Self {
            back_water,
            back_lip,
            spray,
            crest,
            swash,
            foam,
            draw,
            layout,
        })
    }
}

#[derive(Default)]
pub(super) struct Shore {
    coast: Coast,
    pool: Option<(usize, f32)>,
    programs: Option<Programs>,
    failed: bool,
    pending: Option<Patch>,
    active: Option<Simulation>,
}

impl OceanGpu {
    pub fn prepare_shorebreak_source(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        source: Option<&Arc<Source>>,
    ) {
        let Some(r) = self.tidewater.as_mut() else {
            return;
        };
        let controls = self.settings.tidewater;
        let source = source.filter(|_| {
            controls.shore_break_on()
                && controls.shore_strength > 0.0
                && self.settings.blue_water_waves.height > 0.0
        });
        let shore = &mut r.shore;
        if !match (&shore.coast.source, source) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        } {
            shore.coast.reset();
            shore.coast.source = source.cloned();
            shore.pool = None;
            shore.pending = None;
            shore.active = None;
            for slot in r.slots.iter_mut().flatten().filter(|s| s.surf) {
                slot.group0 = group0(
                    device,
                    &r.pipelines.group0,
                    &slot.frame,
                    &r.res.samplers,
                    &r.res.no_shore,
                    0,
                );
                slot.surf = false;
            }
        }
        if shore.failed || shore.programs.is_some() || shore.pending.is_none() {
            return;
        }
        let config = (r.pipelines.samples, r.pipelines.format);
        let key = PipelineJobKey::new(JOB_FAMILY, 1, hash_config(&config));
        if let Some(result) = jobs.take_ready::<Result<Programs, String>>(key) {
            match result {
                Ok(p) => shore.programs = Some(p),
                Err(e) => {
                    shore.failed = true;
                    shore.pending = None;
                    eprintln!("[TIDEWATER] ShoreBreak unavailable, keeping open ocean: {e}");
                }
            }
        } else if !jobs.is_compiling(key) {
            let device = device.clone();
            let layout = r.pipelines.group0.clone();
            let water = r.pipelines.water_layout.clone();
            let draw = r.pipelines.draw_layout.clone();
            jobs.request(key, "Tidewater ShoreBreak", move || {
                Programs::build(&device, &layout, &water, &draw, config.0, config.1)
            });
        }
    }
}

impl OceanGpu {
    /// The ShoreBreak lip and curl, drawn right after the Tidewater water in
    /// the same pass. Returns the draw count.
    pub fn draw_tidewater_shore<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, admitted: crate::ocean::OceanSlotMask) -> u32 {
        self.tidewater.as_ref().map_or(0, |r| r.shore.draw(pass, &r.slots, admitted))
    }
}

impl Shore {
    /// Where pool `index`'s water can sample the shore field this frame (metres,
    /// min x, min z, max x, max z): the active patch and a pending one, padded
    /// for the FFT's horizontal displacement. The water outside it is drawn with
    /// the open-water variant (`TidewaterRenderer::draw`), which assumes
    /// shoreAt's outside value. None: no field can be bound for this pool.
    pub(super) fn surf_rect(&self, index: usize, full_sea: bool) -> Option<[f32; 4]> {
        if self.failed || self.programs.is_none() || !self.pool.is_some_and(|p| p.0 == index) {
            return None;
        }
        if full_sea {
            return Some([f32::NEG_INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::INFINITY]);
        }
        const PAD: f32 = 12.0;
        let span = CELL * SIZE as f32;
        [self.active.as_ref().map(|sim| sim.origin), self.pending.as_ref().map(|p| p.origin)]
            .into_iter()
            .flatten()
            .map(|origin| {
                let [x, z] = origin.map(|i| i as f32 * CELL);
                [x - PAD, z - PAD, x + span + PAD, z + span + PAD]
            })
            .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
    }
    /// The active patch's break zone, camera pool only. The reach is uploaded
    /// here, when the CDLOD selection takes it, so selection and shader agree.
    pub(super) fn break_zone(&mut self, queue: &wgpu::Queue, index: usize, reach: [f32; 2]) -> Option<Arc<BreakZone>> {
        if !self.pool.is_some_and(|p| p.0 == index) {
            return None;
        }
        let sim = self.active.as_mut()?;
        let zone = sim.zone.clone()?;
        if sim.reach_gpu != Some(reach) {
            queue.write_buffer(&sim.field.cells, (SIZE * SIZE * 16) as u64, bytemuck::cast_slice(&[reach[0], reach[1], 0.0, 0.0]));
            sim.reach_gpu = Some(reach);
        }
        Some(zone)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &Pipelines,
        res: &Resources,
        slots: &mut [Option<Slot>],
        index: usize,
        surface: OceanSurface,
        eye: [f32; 2],
        time: f32,
        strength: f32,
        timer: &mut dyn crate::ocean::ShoreTimer,
    ) {
        if self.failed || self.coast.source.is_none() {
            return;
        }
        let pool = (index, surface.plane_height);
        if self.pool != Some(pool) {
            self.active = None;
            self.pending = None;
            self.pool = Some(pool);
        }
        if self.pending.is_none() {
            if let Some(patch) = self.coast.update(index, pool.1, eye) {
                if patch.segments.is_empty() {
                    self.active = None;
                } else {
                    self.pending = Some(patch);
                }
            }
        }
        if let Some(p) = &self.programs {
            if let Some(patch) = self.pending.take() {
                let frame = &slots[index].as_ref().unwrap().frame;
                self.active
                    .get_or_insert_with(|| {
                        Simulation::new(device, queue, p, res, &pipelines.group0, frame)
                    })
                    .upload(queue, patch);
            }
            if let Some(sim) = &mut self.active {
                let bounds = if slots[index].as_ref().unwrap().horizon {
                    [-1e7, -1e7, 1e7, 1e7]
                } else {
                    [
                        surface.minimum[0],
                        surface.minimum[1],
                        surface.maximum[0],
                        surface.maximum[1],
                    ]
                    .map(|v| v / OCEAN_UNITS_PER_METER)
                };
                let time = if let Some(replay) = &mut sim.replay {
                    replay.step(queue, &slots[index].as_ref().unwrap().frame, eye, time)
                } else {
                    time
                };
                sim.encode(queue, encoder, p, res, time, strength, bounds, timer);
            }
        }
        // The simulation binds a neutral field. Only the camera pool's frame
        // can sample the real field (including the mask, queries and lens).
        for (i, slot) in slots.iter_mut().enumerate() {
            let Some(slot) = slot else { continue };
            if let Some(sim) = self.active.as_ref().filter(|_| i == index) {
                slot.group0 = sim.frames[sim.parity].clone();
                slot.surf = true;
            } else if slot.surf {
                slot.group0 = group0(
                    device,
                    &pipelines.group0,
                    &slot.frame,
                    &res.samplers,
                    &res.no_shore,
                    0,
                );
                slot.surf = false;
            }
        }
    }

    pub(super) fn exit_group(&self) -> Option<&wgpu::BindGroup> {
        Some(&self.active.as_ref()?.exit.as_ref()?.group)
    }

    pub(super) fn encode_exit(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &Pipelines,
        res: &Resources,
        slot: &Slot,
        size: (u32, u32),
        shore_only: bool,
    ) {
        let (Some(sim), Some(p), Some(material)) =
            (&mut self.active, &self.programs, &slot.material)
        else {
            return;
        };
        if sim.exit.as_ref().map(|e| e.size) != Some(size) {
            let view = device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("ShoreBreak exit depth"),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Depth32Float,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default());
            let group = group(
                device,
                "ShoreBreak exit",
                &pipelines.draw_layout,
                &[res.draw.as_entire_binding(), V(&view)],
            );
            sim.exit = Some(ExitDepth { size, view, group });
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ShoreBreak water and lip back faces"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &sim.exit.as_ref().unwrap().view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&p.back_water);
        pass.set_bind_group(0, &slot.group0, &[]);
        pass.set_bind_group(1, material, &[]);
        // The output texture cannot also be bound as an input in this pass.
        pass.set_bind_group(2, &res.draw_group, &[]);
        pass.set_vertex_buffer(0, res.positions.slice(..));
        pass.set_index_buffer(res.indices.slice(..), wgpu::IndexFormat::Uint32);
        // Only the ShoreBreak shading reads the exit depth, and it runs only over
        // the shore field's nodes (r_tidewaterAB 32768: all water within 50 m).
        match slot.exit_split.filter(|_| shore_only) {
            Some(count) => {
                let start = u64::from(slot.count) * 16;
                if count > 0 {
                    pass.set_vertex_buffer(1, slot.nodes.slice(start..start + u64::from(count) * 16));
                    pass.draw_indexed(0..res.index_count, 0, 0..count);
                }
            }
            None => {
                pass.set_vertex_buffer(1, slot.nodes.slice(..));
                pass.draw_indexed(0..res.index_count, 0, 0..slot.exit_nodes);
            }
        }
        pass.set_pipeline(&p.back_lip);
        pass.set_bind_group(0, &slot.group0, &[]);
        pass.set_bind_group(1, &sim.draw, &[]);
        pass.set_index_buffer(sim.ribbon.slice(..), wgpu::IndexFormat::Uint16);
        // Last sixty rows of the index buffer cover the sheet (row < 4).
        pass.draw_indexed(2400..6000, 0, 0..sim.segment_count * 2);
    }

    pub fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        slots: &'a [Option<Slot>],
        admitted: crate::ocean::OceanSlotMask,
    ) -> u32 {
        let (Some(sim), Some(p), Some((index, _))) = (&self.active, &self.programs, self.pool)
        else {
            return 0;
        };
        let Some(slot) = slots[index].as_ref().filter(|s| {
            s.surf && s.ready && s.count > 0 && (s.horizon || admitted >> index & 1 != 0)
        }) else {
            return 0;
        };
        pass.set_pipeline(&p.draw);
        pass.set_bind_group(0, &slot.group0, &[]);
        pass.set_bind_group(1, &sim.draw, &[]);
        pass.set_index_buffer(sim.ribbon.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..6000, 0, 0..sim.segment_count * 2);
        1
    }
}

struct ExitDepth {
    size: (u32, u32),
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

struct Simulation {
    zone: Option<Arc<BreakZone>>,
    reach_gpu: Option<[f32; 2]>,
    replay: Option<replay::Replay>,
    exit: Option<ExitDepth>,
    spray: Spray,
    frames: [wgpu::BindGroup; 2],
    field: Field,
    continuation: wgpu::Buffer,
    points: wgpu::Buffer,
    segments: wgpu::Buffer,
    history: wgpu::Buffer,
    previous: wgpu::Buffer,
    crest: wgpu::BindGroup,
    swash: [wgpu::BindGroup; 4],
    foam: [wgpu::BindGroup; 4],
    ribbon: wgpu::Buffer,
    draw: wgpu::BindGroup,
    origin: [i32; 2],
    shift: Option<[i32; 2]>,
    point_count: u32,
    segment_count: u32,
    last: Option<f32>,
    parity: usize,
}

impl Simulation {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        p: &Programs,
        r: &Resources,
        layout: &wgpu::BindGroupLayout,
        frame: &wgpu::Buffer,
    ) -> Self {
        let field = Field::new(device, SIZE as u32);
        let frames = std::array::from_fn(|i| group0(device, layout, frame, &r.samplers, &field, i));
        let continuation = buffer(device, "ShoreBreak substep", 64, U::UNIFORM);
        let points = buffer(
            device,
            "ShoreBreak points",
            LIMIT * std::mem::size_of::<CoastPoint>(),
            U::STORAGE,
        );
        let segments = buffer(device, "ShoreBreak segments", LIMIT * 8, U::STORAGE);
        let cells = &field.cells;
        let history = buffer(
            device,
            "ShoreBreak crest history",
            LIMIT * HISTORY_STRIDE,
            U::STORAGE | U::COPY_SRC,
        );
        let previous = buffer(
            device,
            "ShoreBreak previous crests",
            LIMIT * HISTORY_STRIDE,
            U::STORAGE,
        );
        let slices = &field.slices;
        let flow = [texture(device, SIZE as u32), texture(device, SIZE as u32)];
        fn b(buf: &wgpu::Buffer) -> wgpu::BindingResource<'_> {
            buf.as_entire_binding()
        }
        let crest = group(
            device,
            "ShoreBreak crest",
            &p.crest.layout,
            &[
                b(&field.params),
                V(&r.displacement.sampled),
                b(&r.ocean),
                b(&points),
                b(&previous),
                b(&history),
                b(slices),
            ],
        );
        let swash = std::array::from_fn(|i| {
            group(
                device,
                "ShoreBreak swash",
                &p.swash.layout,
                &[
                    b(if i < 2 { &field.params } else { &continuation }),
                    b(cells),
                    b(slices),
                    V(&flow[i % 2]),
                    V(&flow[1 - i % 2]),
                    V(&field.wet[i % 2]),
                    V(&field.wet[1 - i % 2]),
                ],
            )
        });
        let foam = std::array::from_fn(|i| {
            let j = i % 2;
            group(
                device,
                "ShoreBreak foam",
                &p.foam.layout,
                &[
                    b(if i < 2 { &field.params } else { &continuation }),
                    b(cells),
                    b(slices),
                    V(&flow[1 - j]),
                    V(&field.foam[j]),
                    V(&field.lace[j]),
                    V(&field.foam[1 - j]),
                    V(&field.lace[1 - j]),
                    V(&field.view),
                    V(&field.surface),
                ],
            )
        });
        // LipRibbon.buildGeometry. Ten columns per 19.5 cm segment. The barrel
        // tint precedes the sheet, then the wall, fillet and outer curve blend over it.
        use wgpu::util::DeviceExt;
        let mut indices = Vec::<u16>::with_capacity(6000);
        for row in (149..161)
            .chain(141..149)
            .chain(68..80)
            .chain(60..68)
            .chain(0..60)
        {
            for col in 0..10 {
                let a = row * 11 + col;
                indices.extend([a, a + 11, a + 1, a + 1, a + 11, a + 12]);
            }
        }
        let ribbon = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ShoreBreak lip ribbon"),
            contents: bytemuck::cast_slice(&indices),
            usage: U::INDEX,
        });
        let draw = group(
            device,
            "ShoreBreak spray",
            &p.layout,
            &[
                b(&field.params),
                b(&segments),
                b(slices),
                V(&r.foam.sampled),
            ],
        );
        Self {
            replay: replay::Replay::requested(),
            zone: None,
            reach_gpu: None,
            exit: None,
            spray: Spray::new(device, queue, &p.spray, &field, &segments),
            frames,
            field,
            continuation,
            points,
            segments,
            history,
            previous,
            crest,
            swash,
            foam,
            ribbon,
            draw,
            origin: [0; 2],
            shift: None,
            point_count: 0,
            segment_count: 0,
            last: None,
            parity: 0,
        }
    }

    fn upload(&mut self, queue: &wgpu::Queue, mut patch: Patch) {
        if let Some(replay) = &mut self.replay {
            replay.align(&mut patch);
        }
        self.shift = Some(std::array::from_fn(|i| patch.origin[i] - self.origin[i]));
        self.origin = patch.origin;
        self.zone = BreakZone::new(patch.origin, &patch.cells, &patch.points).map(Arc::new);
        self.point_count = patch.points.len() as u32;
        self.segment_count = patch.segments.len() as u32;
        queue.write_buffer(&self.points, 0, bytemuck::cast_slice(&patch.points));
        queue.write_buffer(&self.segments, 0, bytemuck::cast_slice(&patch.segments));
        queue.write_buffer(&self.field.cells, 0, bytemuck::cast_slice(&patch.cells));
    }

    #[allow(clippy::too_many_arguments)]
    fn encode(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        p: &Programs,
        r: &Resources,
        time: f32,
        strength: f32,
        bounds: [f32; 4],
        timer: &mut dyn crate::ocean::ShoreTimer,
    ) {
        use crate::ocean::ShorePhase;
        let dt = self.last.map_or(0., |t| time - t);
        if self.shift.is_none() && dt == 0. {
            return;
        }
        // Limit CFL for 19.53 cm cells, h <= 1.55 m and velocity <= 7.5 m/s.
        // After a discontinuity restart at rest instead of advancing an old wave train.
        let reset = self.last.is_none() || !(0.0..=0.25).contains(&dt);
        let elapsed = if reset { 0. } else { dt.min(0.10) };
        let steps = ((elapsed * 125.).ceil() as usize).clamp(1, 13);
        self.last = Some(time);
        let changed = self.shift.is_some();
        let shift = self.shift.take().unwrap_or_default();
        let [x, z] = self.origin.map(|i| i as f32 * CELL);
        let mut params = [
            [x, z, CELL, SIZE as f32],
            [
                shift[0] as f32,
                shift[1] as f32,
                f32::from(changed),
                f32::from(reset),
            ],
            [
                self.point_count as f32,
                strength,
                time,
                elapsed / steps as f32,
            ],
            bounds,
        ];
        queue.write_buffer(&self.field.params, 0, bytemuck::cast_slice(&params));
        if steps > 1 {
            params[1] = [0.; 4];
            queue.write_buffer(&self.continuation, 0, bytemuck::cast_slice(&params));
        }
        // Three compute passes, one per timed phase. The work and its order
        // are unchanged; pass boundaries only add the barriers wgpu already
        // inserts between these dependent dispatches.
        fn compute(encoder: &mut wgpu::CommandEncoder) -> wgpu::ComputePass<'_> {
            encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Tidewater ShoreBreak"),
                timestamp_writes: None,
            })
        }
        timer.encoder(encoder, ShorePhase::Crests, false);
        {
            let mut pass = compute(encoder);
            pass.set_bind_group(0, &r.sim_group0, &[]);
            pass.set_pipeline(&p.crest.pipeline);
            pass.set_bind_group(1, &self.crest, &[]);
            pass.dispatch_workgroups(self.point_count.div_ceil(64), 1, 1);
        }
        timer.encoder(encoder, ShorePhase::Crests, true);
        timer.encoder(encoder, ShorePhase::Grid, false);
        {
            let mut pass = compute(encoder);
            pass.set_bind_group(0, &r.sim_group0, &[]);
            for step in 0..steps {
                let k = self.parity + if step == 0 { 0 } else { 2 };
                pass.set_pipeline(&p.swash.pipeline);
                pass.set_bind_group(1, &self.swash[k], &[]);
                pass.dispatch_workgroups(SIZE as u32 / 8, SIZE as u32 / 8, 1);
                pass.set_pipeline(&p.foam.pipeline);
                pass.set_bind_group(1, &self.foam[k], &[]);
                pass.dispatch_workgroups(SIZE as u32 / 8, SIZE as u32 / 8, 1);
                self.parity = 1 - self.parity;
            }
        }
        timer.encoder(encoder, ShorePhase::Grid, true);
        timer.encoder(encoder, ShorePhase::Particles, false);
        {
            let mut pass = compute(encoder);
            self.spray.step(
                &mut pass,
                &p.spray,
                &self.frames[self.parity],
                self.segment_count,
            );
        }
        timer.encoder(encoder, ShorePhase::Particles, true);
        encoder.copy_buffer_to_buffer(
            &self.history,
            0,
            &self.previous,
            0,
            u64::from(self.point_count) * HISTORY_STRIDE as u64,
        );
    }
}
