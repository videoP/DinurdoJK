//! r_tidewaterVehicleWake: vehicles in and through the sea. `sim` (the CPU) throws the spray and lays the foam,
//! ported from WakeSplashEffects ((c) 2026 Matt Chambers, MIT, release-licenses/WakeSplashEffects-MIT.txt). The foam is
//! drawn into maps about the camera (`VehicleWake__FoamMap`) that the water shader lays out as churned foam
//! (tw_vehicle_foam); the spray is drawn over the finished scene (`VehicleWake__Draw`). The water itself is pushed
//! about by the shared Fluid Ninja wake (`VehicleWake::pushes`), in place of the reference's own wave simulation.
use super::*;
use crate::vehicle_fx::{VehicleFrame, VehicleSample};
use glam::{Affine3A, Mat3A, Vec2, Vec3A};
use jka_river::river_ninja::{ActorKind, ActorSample, IMPACT_TRACKS, MAX_TRACKS, VEHICLE_TRACKS};
use sim::{look, Craft, Kind, Sim, Water, PUSH_CRAFT, PUSH_SLOTS};

mod sim;
mod textures;

/// Its pipeline job slot, past the wind spray's.
pub(super) const JOB_SLOT: u32 = wind_spray::JOB_SLOT + 1;
/// The foam maps: the near and the far one, as wide as the reference's (m).
const MAP_SIDES_M: [f32; 2] = [96.0, 640.0];
/// `VF_MAP_TEXELS` of tw_vehicle_foam.slang.
const MAP_TEXELS: u32 = 2048;
const MAP_MIPS: u32 = 5;
/// The foam changes slowly: its maps are drawn no more often than this.
const MAP_SECONDS: f32 = 1.0 / 60.0;
/// A vehicle is looked at from this far above the water, and this deep in it (m).
const REACH_ABOVE_M: f32 = 25.0;
const REACH_BELOW_M: f32 = 60.0;
/// Without a vehicle near the water or anything of its wake left for this long, the maps go.
const IDLE_SECONDS: f32 = 20.0;
/// Water queries of a vehicle: its middle and four round it.
const PROBES: usize = 5;
const PUSH_ID: usize = MAX_TRACKS + IMPACT_TRACKS;
const _: () = assert!(VEHICLE_TRACKS == PUSH_SLOTS);

/// `Sprite` of VehicleWake__Draw.slang.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Sprite {
    pos: [f32; 3],
    width: f32,
    vel: [f32; 3],
    along: f32,
    alpha: f32,
    age: f32,
    angle: f32,
    look: u32,
}

/// `FoamPatch` of VehicleWake__FoamMap.slang.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FoamPatch {
    at: [f32; 2],
    size: [f32; 2],
    angle: f32,
    age: f32,
    alpha: f32,
    look: f32,
}

/// Drops drawn for one of the simulation's droplet clusters.
const CLUSTER: u32 = 10;

pub(super) struct Programs {
    layout: wgpu::BindGroupLayout,
    sprites: wgpu::RenderPipeline,
    drops: wgpu::RenderPipeline,
    foam_layout: wgpu::BindGroupLayout,
    foam: wgpu::RenderPipeline,
    mip: wgpu::RenderPipeline,
    textures: textures::Textures,
}

const MAP_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

impl Programs {
    fn build(device: &wgpu::Device, frame: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, samples: u32) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let depth = if samples > 1 { DepthMs } else { Unfilterable };
        let table = [(0, ReadStorage), (1, depth), (2, TextureArray), (3, ReadStorage), (4, Uniform),
            (18, Texture), (19, Uniform)]; // tw_cloud_shadow
        let layout = group1_layout(device, "Tidewater vehicle spray", &table, wgpu::ShaderStages::VERTEX_FRAGMENT);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Tidewater vehicle spray"),
            bind_group_layouts: &[Some(frame), Some(&layout)],
            immediate_size: 0,
        });
        let defines = if samples > 1 { std::collections::BTreeMap::from([("SPRAY_MS".to_owned(), "1".to_owned())]) } else { Default::default() };
        let ids = table.map(|entry| entry.0);
        let groups: &[&[u32]] = &[&GROUP0, &ids];
        let source = source!("VehicleWake__Draw");
        let draw = |label, vertex, fragment| -> Result<wgpu::RenderPipeline, String> {
            let vs = stage_with(device, source, vertex, Stage::Vertex, &defines, groups, (1, 1, 1))?;
            let fs = stage_with(device, source, fragment, Stage::Fragment, &defines, groups, (1, 1, 1))?;
            Ok(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &vs, entry_point: Some(vertex), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: &fs,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                multiview_mask: None,
                cache: crate::pipeline_cache::get().as_ref(),
            }))
        };
        let sprites = draw("Tidewater vehicle spray", "vs", "fs")?;
        let drops = draw("Tidewater vehicle drops", "drops_vs", "drops_fs")?;

        let visibility = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let foam_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Tidewater vehicle foam"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                layout_entry(1, TextureArray, visibility),
                layout_entry(2, ReadStorage, visibility),
                layout_entry(3, Uniform, visibility),
            ],
        });
        let source = source!("VehicleWake__FoamMap");
        let groups: &[&[u32]] = &[&[0, 1, 2, 3]];
        let vs = stage(device, source, "vs", Stage::Vertex, groups, (1, 1, 1))?;
        let fs = stage(device, source, "fs", Stage::Fragment, groups, (1, 1, 1))?;
        // Stacked as patches of foam cover the water: a + below (1 - a), each channel by its own.
        let over = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrc, operation: wgpu::BlendOperation::Add };
        let foam = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Tidewater vehicle foam"),
            layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Tidewater vehicle foam"),
                bind_group_layouts: &[Some(&foam_layout)],
                immediate_size: 0,
            })),
            vertex: wgpu::VertexState { module: &vs, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &fs,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: MAP_FORMAT,
                    blend: Some(wgpu::BlendState { color: over, alpha: over }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        });
        let mip = mip_pipeline(device, "Tidewater vehicle foam mip", MAP_FORMAT)?;
        if let Some(error) = futures_lite::future::block_on(scope.pop()) { return Err(error.to_string()); }
        Ok(Self { layout, sprites, drops, foam_layout, foam, mip, textures: textures::Textures::generate() })
    }
}

/// A storage buffer that grows with what is written to it.
#[derive(Default)]
struct Growing { buffer: Option<wgpu::Buffer>, bytes: u64 }
impl Growing {
    /// True when the buffer is a new one.
    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, label: &str, data: &[u8]) -> bool {
        let need = (data.len() as u64).max(4096);
        let grown = self.buffer.is_none() || self.bytes < need;
        if grown {
            self.bytes = need.next_power_of_two();
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: self.bytes,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        if let Some(buffer) = self.buffer.as_ref().filter(|_| !data.is_empty()) { queue.write_buffer(buffer, 0, data); }
        grown
    }
}

/// The textures `textures` made.
struct Sheets { sheets: wgpu::TextureView, lace: wgpu::TextureView }
impl Sheets {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, made: &textures::Textures) -> Self {
        let texture = |label, size, layers, mips, data: &[u8]| device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        }, wgpu::util::TextureDataOrder::LayerMajor, data).create_view(&Default::default());
        Self {
            sheets: texture("Tidewater vehicle spray sheets", textures::SHEET_SIZE, textures::LAYERS, textures::SHEET_MIPS, &made.sheets),
            lace: texture("Tidewater vehicle foam lace", textures::LACE_SIZE, 1, textures::LACE_MIPS, &made.lace),
        }
    }
}

/// The foam about the camera, seen from above: layer 0 the near map, 1 the far one.
struct FoamMap {
    sampled: wgpu::TextureView,
    /// `[layer][mip]`, and what each next mip is drawn from.
    targets: [Vec<wgpu::TextureView>; 2],
    mip_groups: [Vec<wgpu::BindGroup>; 2],
    /// `FoamWindow` of each layer, and `TwVehicleFoam`.
    windows: [wgpu::Buffer; 2],
    uniform: wgpu::Buffer,
    groups: Option<[wgpu::BindGroup; 2]>,
    /// A layer with foam in it.
    filled: [bool; 2],
    drawn_at: f32,
}
impl FoamMap {
    fn new(device: &wgpu::Device, programs: &Programs, sampler: &wgpu::Sampler) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Tidewater vehicle foam map"),
            size: wgpu::Extent3d { width: MAP_TEXELS, height: MAP_TEXELS, depth_or_array_layers: 2 },
            mip_level_count: MAP_MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: MAP_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let targets = [0, 1].map(|layer| (0..MAP_MIPS).map(|mip| texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_mip_level: mip,
            mip_level_count: Some(1),
            base_array_layer: layer,
            array_layer_count: Some(1),
            ..Default::default()
        })).collect::<Vec<_>>());
        let mip_layout = programs.mip.get_bind_group_layout(0);
        let mip_groups = [0, 1].map(|layer: usize| targets[layer][..MAP_MIPS as usize - 1].iter().map(|from| group(device, "Tidewater vehicle foam mip",
            &mip_layout, &[wgpu::BindingResource::TextureView(from), wgpu::BindingResource::Sampler(sampler)])).collect::<Vec<_>>());
        let uniform = |label, size| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Self {
            sampled: texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() }),
            targets, mip_groups,
            windows: [0, 1].map(|_| uniform("Tidewater vehicle foam window", 16)),
            uniform: uniform("Tidewater vehicle foam", 32),
            groups: None,
            filled: [false; 2],
            drawn_at: f32::NEG_INFINITY,
        }
    }
}

#[derive(Default)]
pub(super) struct VehicleWake {
    programs: Option<Programs>,
    failed: bool,
    sim: Sim,
    /// The pool plane the simulation's heights are from (map units), and the renderer's clock at its last step.
    plane: Option<f32>,
    stepped: f32,
    /// Vehicles near the water this frame, for the queries: id, middle (xz m) and the reach of the outer probes.
    probed: Vec<(u16, Vec2, f32)>,
    last_busy: f32,
    sheets: Option<Sheets>,
    map: Option<FoamMap>,
    /// Where there is foam (xz min, max; m).
    foam_rect: Option<[f32; 4]>,
    sprites: Growing,
    patches: Growing,
    params: Option<wgpu::Buffer>,
    /// Drops, then the sprites after them in `sprites`.
    counts: [u32; 2],
    draw_group: Option<(wgpu::TextureView, wgpu::TextureView, wgpu::BindGroup)>,
    /// The pool whose frame this view's spray is drawn with.
    slot: Option<usize>,
    scratch: Vec<(u16, Sprite)>,
}

/// A pool of the camera's sea: its number, footprint (render units, xz min, max) and whether it goes on to the sky.
pub(super) struct SeaPool { pub index: usize, pub bounds: [f32; 4], pub open: bool }

/// The plane through a vehicle's last answered queries.
fn water_under(query: &water_query::WaterQuery, now: f64, id: u16) -> Option<Water> {
    if !query.cpu_valid || !(0.0..0.3).contains(&(now - query.result_time)) { return None; }
    let start = query.slots.get("vehicle_wake")?.start;
    let first = (0..PUSH_CRAFT).map(|i| start + i * PROBES).find(|&i| query.result_inputs[i][2] == f32::from(id) + 1.0)?;
    let at: [Vec2; PROBES] = std::array::from_fn(|i| Vec2::new(query.result_inputs[first + i][0], query.result_inputs[first + i][1]));
    let height: [f32; PROBES] = std::array::from_fn(|i| query.cpu[first + i][0]);
    if height.iter().any(|h| !h.is_finite()) { return None; }
    let slope = Vec2::new((height[1] - height[2]) / (at[1].x - at[2].x).max(0.1), (height[3] - height[4]) / (at[3].y - at[4].y).max(0.1));
    Some(Water { at: at[0], height: height.iter().sum::<f32>() / PROBES as f32, slope: slope.clamp(Vec2::splat(-0.4), Vec2::splat(0.4)) })
}

/// A vehicle's model space in Tidewater metres over `plane`.
fn to_world(vehicle: &VehicleSample, plane: f32) -> Affine3A {
    let render = |p: [f32; 3]| Vec3A::from_array(crate::scene::render_position(p)) / OCEAN_UNITS_PER_METER;
    let [x, y, z] = vehicle.axis.map(render);
    Affine3A { matrix3: Mat3A::from_cols(x, y, z), translation: render(vehicle.origin) - Vec3A::Y * (plane / OCEAN_UNITS_PER_METER) }
}

impl VehicleWake {
    /// Where foam lies on a pool's plane, for the nodes that need its shading.
    pub(super) fn foam_on(&self, plane: f32) -> Option<[f32; 4]> {
        self.foam_rect.filter(|_| self.map.is_some() && self.plane == Some(plane))
    }
    /// The maps, the lace and `TwVehicleFoam`, for a pool on the wake's plane.
    pub(super) fn bindings(&self, plane: f32) -> Option<(&wgpu::TextureView, &wgpu::TextureView, &wgpu::Buffer)> {
        if self.plane != Some(plane) { return None; }
        Some((&self.map.as_ref()?.sampled, &self.sheets.as_ref()?.lace, &self.map.as_ref()?.uniform))
    }

    /// The actors for the shared wake: a vehicle in the water pushes it where its parts cut the surface, not by its box.
    pub(super) fn wake_actors(&self, actors: &[ActorSample], time_ms: i32) -> Option<Vec<ActorSample>> {
        let plane = self.plane.filter(|_| !self.sim.wet.is_empty() || self.sim.pushes().next().is_some())?;
        let wet = |a: &&ActorSample| !(a.kind != ActorKind::Impact && self.sim.wet.contains(&a.id));
        let mut out: Vec<ActorSample> = actors.iter().filter(wet).copied().collect();
        out.extend(self.sim.pushes().map(|push| {
            let at = [push.at.x * OCEAN_UNITS_PER_METER, -push.at.y * OCEAN_UNITS_PER_METER, plane];
            // Its radius is the half extent; the height is only the band that touches the water.
            let half = [push.radius * OCEAN_UNITS_PER_METER, push.radius * OCEAN_UNITS_PER_METER, 20.0];
            ActorSample { id: (PUSH_ID + push.slot) as u16, kind: ActorKind::Impact, continuity: push.continuity, time_ms, origin_map: at,
                mins_map: std::array::from_fn(|i| at[i] - half[i]), maxs_map: std::array::from_fn(|i| at[i] + half[i]),
                velocity_map_s: None, grounded: false, river_bones: None }
        }));
        Some(out)
    }

    /// Let go of the wake and its memory, not of the pipelines.
    fn clear(&mut self) {
        *self = Self { programs: self.programs.take(), failed: self.failed, sheets: self.sheets.take(), ..Default::default() };
    }

    /// Ask the water for its height about each vehicle.
    fn ask(&self, query: &mut water_query::WaterQuery) {
        if self.probed.is_empty() && !query.slots.contains_key("vehicle_wake") { return; }
        let Ok(start) = query.allocate("vehicle_wake", PUSH_CRAFT * PROBES) else { return };
        query.inputs[start..start + PUSH_CRAFT * PROBES].fill([0.0; 4]);
        for (i, &(id, at, reach)) in self.probed.iter().enumerate() {
            for (k, offset) in [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().enumerate() {
                let p = at + offset * reach;
                // z: the vehicle, for the answer; the GPU reads only xy.
                query.inputs[start + i * PROBES + k] = [p.x, p.y, f32::from(id) + 1.0, 0.0];
            }
        }
    }

    fn collect_foam(&mut self, near: [f32; 2], far: [f32; 2]) -> ([std::ops::Range<u32>; 2], Vec<FoamPatch>) {
        // What the near map shows alone (vehicleFoamMap: up to 0.75 of its half) needs no place in the far one.
        let (reach, core) = (0.5 * MAP_SIDES_M[0], 0.375 * MAP_SIDES_M[0]);
        let mut lists = [Vec::new(), Vec::new()];
        for kind in [Kind::Foam, Kind::SplashFoam, Kind::Upwell] {
            let look = look(kind);
            for p in &self.sim.particles[kind as usize] {
                let alpha = p.alpha(look);
                if alpha < 0.004 { continue; }
                let (size, stretch) = (p.size(look), p.aspect.max(1.0).sqrt());
                let patch = FoamPatch { at: [p.pos.x, p.pos.z], size: [size / stretch, size * stretch], angle: p.angle, age: p.aged(), alpha,
                    look: (kind as u32 - Kind::Foam as u32) as f32 + p.seed.min(0.999) };
                let half = 0.71 * size * stretch;
                let off = |c: [f32; 2]| (p.pos.x - c[0]).abs().max((p.pos.z - c[1]).abs());
                if off(near) - half < reach { lists[0].push(patch); }
                if off(near) + half > core && off(far) - half < 0.5 * MAP_SIDES_M[1] { lists[1].push(patch); }
            }
        }
        let [mut all, rest] = lists;
        let split = all.len() as u32;
        all.extend(rest);
        ([0..split, split..all.len() as u32], all)
    }

    /// Draw the foam maps afresh.
    fn draw_foam(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, sampler: &wgpu::Sampler, eye: Vec3, now: f32) {
        if self.map.as_ref().is_some_and(|map| (0.0..MAP_SECONDS).contains(&(now - map.drawn_at))) { return; }
        // Each map moves by whole texels of its coarsest mip.
        let centre = MAP_SIDES_M.map(|side| {
            let step = side / MAP_TEXELS as f32 * (1 << (MAP_MIPS - 1)) as f32;
            [(eye.x / step).round() * step, (eye.z / step).round() * step]
        });
        let (ranges, patches) = self.collect_foam(centre[0], centre[1]);
        let bounds = patches.iter().fold(None, |r: Option<[f32; 4]>, p| {
            // Room for what is laid until the next look at it.
            let half = 0.71 * p.size[1] + 4.0;
            let own = [p.at[0] - half, p.at[1] - half, p.at[0] + half, p.at[1] + half];
            Some(r.map_or(own, |r| [r[0].min(own[0]), r[1].min(own[1]), r[2].max(own[2]), r[3].max(own[3])]))
        });
        self.foam_rect = bounds;
        let grown = self.patches.write(device, queue, "Tidewater vehicle foam patches", bytemuck::cast_slice(&patches));
        let (Some(programs), Some(sheets), Some(map), Some(buffer)) = (self.programs.as_ref(), self.sheets.as_ref(), self.map.as_mut(), self.patches.buffer.as_ref())
            else { return };
        map.drawn_at = now;
        for (window, (at, side)) in map.windows.iter().zip(centre.iter().zip(MAP_SIDES_M)) {
            queue.write_buffer(window, 0, bytemuck::bytes_of(&[at[0], at[1], 1.0 / side, 0.0]));
        }
        queue.write_buffer(&map.uniform, 0, bytemuck::bytes_of(&[
            [centre[0][0], centre[0][1], 1.0 / MAP_SIDES_M[0], f32::from(bounds.is_some())],
            [centre[1][0], centre[1][1], 1.0 / MAP_SIDES_M[1], 0.0],
        ]));
        if grown || map.groups.is_none() {
            map.groups = Some([0, 1].map(|layer: usize| group(device, "Tidewater vehicle foam", &programs.foam_layout, &[
                wgpu::BindingResource::Sampler(sampler), wgpu::BindingResource::TextureView(&sheets.sheets), buffer.as_entire_binding(),
                map.windows[layer].as_entire_binding(),
            ])));
        }
        let Some(groups) = map.groups.as_ref() else { return };
        for (layer, range) in ranges.into_iter().enumerate() {
            if range.is_empty() && !map.filled[layer] { continue; }
            map.filled[layer] = !range.is_empty();
            for (mip, target) in map.targets[layer].iter().enumerate() {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Tidewater vehicle foam"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                });
                if range.is_empty() { continue; }
                if mip == 0 {
                    pass.set_pipeline(&programs.foam);
                    pass.set_bind_group(0, &groups[layer], &[]);
                    pass.draw(0..6, range.clone());
                } else {
                    pass.set_pipeline(&programs.mip);
                    pass.set_bind_group(0, &map.mip_groups[layer][mip - 1], &[]);
                    pass.draw(0..3, 0..1);
                }
            }
        }
    }

    /// The spray's instances: the drops, then the sprites from far to near.
    fn collect_spray(&mut self, eye: Vec3, forward: Vec3) -> Vec<Sprite> {
        const BINS: usize = 4096;
        let mut out = Vec::new();
        let mut sprites = std::mem::take(&mut self.scratch);
        sprites.clear();
        for kind in [Kind::Drops, Kind::Sheet, Kind::Skirt, Kind::Slam, Kind::Cloud, Kind::SplashMist, Kind::Mist, Kind::Haze] {
            let look = look(kind);
            for p in &self.sim.particles[kind as usize] {
                let size = p.size(look);
                let along = if look.stretch[0] > 0.0 { size * (look.stretch[0] + look.stretch[1] * p.vel.length()) } else { 0.0 };
                let to = p.pos - eye;
                if to.dot(forward) < -along.max(size) { continue; }
                let alpha = self.sim.shown_alpha(kind, p, eye);
                if alpha < 0.004 { continue; }
                let sprite = Sprite { pos: p.pos.to_array(), width: size.max(0.01), vel: p.vel.to_array(), along, alpha, age: p.aged(), angle: p.angle,
                    look: kind as u32 | ((p.seed * 3.999) as u32) << 8 | ((p.seed * 65535.0) as u32) << 16 };
                if kind == Kind::Drops { out.push(sprite); continue; }
                // The square of the distance by its float's leading bits: 64 bins each time the distance doubles.
                let bin = ((to.length_squared().to_bits() >> 16) as usize).saturating_sub(117 << 7).min(BINS - 1);
                sprites.push(((BINS - 1 - bin) as u16, sprite));
            }
        }
        self.counts = [out.len() as u32, sprites.len() as u32];
        let mut starts = [0u32; BINS];
        for (bin, _) in &sprites { starts[usize::from(*bin)] += 1; }
        let mut next = out.len() as u32;
        for start in &mut starts { (*start, next) = (next, next + *start); }
        out.resize(next as usize, Zeroable::zeroed());
        for (bin, sprite) in &sprites {
            let at = &mut starts[usize::from(*bin)];
            out[*at as usize] = *sprite;
            *at += 1;
        }
        self.scratch = sprites;
        out
    }
}

/// What a frame's vehicle wake needs to know of the view.
pub(super) struct SprayView { pub slot: usize, pub eye: Vec3, pub forward: Vec3, pub under: bool, pub room_light: bool }

impl TidewaterRenderer {
    /// Compile the pipelines and make the textures on a worker once there is a vehicle about.
    pub(super) fn request_vehicle_wake(&mut self, jobs: &mut crate::pipeline_jobs::PipelineJobManager, device: &wgpu::Device, wanted: bool) {
        use crate::pipeline_jobs::{hash_config, PipelineJobKey};
        if !wanted || self.vehicle.programs.is_some() || self.vehicle.failed { return; }
        let (samples, format) = (self.pipelines.samples, self.pipelines.format);
        let key = PipelineJobKey::new(JOB_FAMILY, JOB_SLOT, hash_config(&(samples, format)));
        match jobs.take_ready::<Result<Programs, String>>(key) {
            Some(Ok(programs)) => self.vehicle.programs = Some(programs),
            Some(Err(error)) => {
                self.vehicle.failed = true;
                eprintln!("[TIDEWATER] vehicle wakes unavailable: {error}");
            }
            None if jobs.is_failed(key) => self.vehicle.failed = true,
            None if !jobs.is_compiling(key) => {
                let (device, frame) = (device.clone(), self.pipelines.group0.clone());
                jobs.request(key, "Tidewater vehicle wake", move || Programs::build(&device, &frame, format, samples));
            }
            None => {}
        }
    }

    /// Let this frame's vehicles meet the sea at `plane` (map units). `eye` in render units.
    pub(super) fn step_vehicle_wake(&mut self, device: &wgpu::Device, frame: Option<&VehicleFrame>, amount: f32, plane: f32, pools: &[SeaPool],
        masks: &super::super::OceanMasks, eye: Vec3) {
        let had_map = self.vehicle.map.is_some();
        let w = &mut self.vehicle;
        if amount <= 0.0 || w.programs.is_none() {
            if w.plane.is_some() { w.clear(); }
            if had_map { self.rebind_pools(); }
            return;
        }
        if w.plane != Some(plane) {
            w.clear();
            (w.plane, w.stepped, w.last_busy) = (Some(plane), self.time, f32::NEG_INFINITY);
        }
        let dt = self.time - w.stepped;
        w.stepped = self.time;
        let over = |at: Vec3A| {
            let at = [at.x * OCEAN_UNITS_PER_METER, at.z * OCEAN_UNITS_PER_METER];
            pools.iter().any(|p| if at[0] < p.bounds[0] || at[0] > p.bounds[2] || at[1] < p.bounds[1] || at[1] > p.bounds[3] { p.open }
                else { masks.contains(p.index, at) })
        };
        let eye = Vec3A::from(eye) / OCEAN_UNITS_PER_METER - Vec3A::Y * (plane / OCEAN_UNITS_PER_METER);
        let mut near: Vec<(f32, &VehicleSample, Affine3A, Vec3A, f32)> = frame.iter().flat_map(|frame| &frame.vehicles).filter_map(|vehicle| {
            let to_world = to_world(vehicle, plane);
            let (lo, hi) = (Vec3A::from_array(vehicle.hull.mins), Vec3A::from_array(vehicle.hull.maxs));
            let centre = to_world.transform_point3a((lo + hi) * 0.5);
            let half = (hi - lo) * 0.5;
            let reach = to_world.matrix3.x_axis.abs() * half.x + to_world.matrix3.y_axis.abs() * half.y + to_world.matrix3.z_axis.abs() * half.z;
            let away = (centre - eye).length();
            let here = centre.is_finite() && centre.y - reach.y < REACH_ABOVE_M && centre.y + reach.y > -REACH_BELOW_M
                && away < 0.5 * MAP_SIDES_M[1] && over(centre);
            here.then(|| (away, vehicle, to_world, centre, reach.x.max(reach.z)))
        }).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(PUSH_CRAFT);
        w.probed = near.iter().map(|(_, vehicle, _, centre, reach)| (vehicle.id, Vec2::new(centre.x, centre.z), (0.6 * reach).clamp(1.0, 6.0))).collect();
        let now = f64::from(self.time);
        let crafts: Vec<Craft> = near.iter().filter_map(|(_, vehicle, to_world, ..)| Some(Craft { id: vehicle.id, continuity: vehicle.continuity,
            hull: &vehicle.hull, to_world: *to_world, water: water_under(&self.query, now, vehicle.id)? })).collect();
        w.sim.step(dt, amount, &crafts);
        if !near.is_empty() || w.sim.alive() {
            w.last_busy = self.time;
            if w.map.is_none() {
                if let Some(programs) = w.programs.as_ref() { w.map = Some(FoamMap::new(device, programs, &self.res.samplers[1])); }
            }
        } else if self.time - w.last_busy > IDLE_SECONDS {
            (w.map, w.sprites, w.patches, w.draw_group, w.foam_rect) = (None, Default::default(), Default::default(), None, None);
        }
        if had_map != self.vehicle.map.is_some() { self.rebind_pools(); }
    }

    pub(super) fn ask_vehicle_water(&mut self) { self.vehicle.ask(&mut self.query); }

    /// Upload this frame's foam and spray. `view` None: nothing to draw them with.
    pub(super) fn prepare_vehicle_spray(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, view: Option<SprayView>) {
        let now = self.time;
        let w = &mut self.vehicle;
        w.slot = None;
        let (Some(view), true) = (view, w.map.is_some()) else { return };
        w.draw_foam(device, queue, encoder, &self.res.samplers[1], view.eye, now);
        if view.under { return; }
        let sprites = w.collect_spray(view.eye, view.forward);
        if sprites.is_empty() { return; }
        if w.sprites.write(device, queue, "Tidewater vehicle spray", bytemuck::cast_slice(&sprites)) { w.draw_group = None; }
        let params = w.params.get_or_insert_with(|| device.create_buffer(&wgpu::BufferDescriptor { label: Some("Tidewater vehicle spray params"), size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        queue.write_buffer(params, 0, bytemuck::bytes_of(&[f32::from(view.room_light), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]));
        w.slot = Some(view.slot);
    }

    /// The textures, before the materials that bind their lace.
    pub(super) fn upload_vehicle_sheets(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let w = &mut self.vehicle;
        if w.map.is_none() || w.sheets.is_some() { return; }
        w.sheets = w.programs.as_ref().map(|programs| Sheets::new(device, queue, &programs.textures));
    }
}

impl OceanGpu {
    /// The vehicles of this frame, for their wakes.
    pub fn set_vehicle_fx(&mut self, frame: Option<std::sync::Arc<VehicleFrame>>) { self.vehicle_fx = frame; }

    /// What the vehicles have sounded like at the sea since the last call.
    pub fn take_vehicle_water_sounds(&mut self) -> Vec<crate::vehicle_fx::WaterSound> {
        let Some(w) = self.tidewater.as_mut().map(|r| &mut r.vehicle) else { return Vec::new() };
        let Some(plane) = w.plane else { return Vec::new() };
        w.sim.heard.drain(..).map(|heard| {
            let at = heard.at * OCEAN_UNITS_PER_METER;
            crate::vehicle_fx::WaterSound { vehicle: heard.id, kind: heard.kind, origin: crate::scene::jka_position([at.x, at.y + plane, at.z]),
                speed: heard.speed, size: heard.size }
        }).collect()
    }

    pub fn tidewater_vehicle_spray_active(&self) -> bool {
        self.tidewater.as_ref().is_some_and(|r| r.vehicle.slot.is_some())
    }

    /// The vehicles' spray over the finished scene, tested against and softened by its depth.
    pub fn draw_tidewater_vehicle_spray(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView, resolve: Option<&wgpu::TextureView>, depth: &wgpu::TextureView) {
        let Some(r) = self.tidewater.as_mut() else { return };
        let w = &mut r.vehicle;
        let (Some(slot), Some(programs), Some(sheets), Some(sprites), Some(params)) = (w.slot.and_then(|i| r.slots[i].as_ref()), w.programs.as_ref(),
            w.sheets.as_ref(), w.sprites.buffer.as_ref(), w.params.as_ref()) else { return };
        if w.draw_group.as_ref().is_none_or(|(view, cloud, _)| view != depth || *cloud != r.cloud.0) {
            use wgpu::BindingResource::TextureView as V;
            w.draw_group = Some((depth.clone(), r.cloud.0.clone(), group(device, "Tidewater vehicle spray", &programs.layout, &[
                sprites.as_entire_binding(), V(depth), V(&sheets.sheets), r.res.query_results.as_entire_binding(), params.as_entire_binding(),
                V(&r.cloud.0), r.cloud.1.as_entire_binding(),
            ])));
        }
        let Some((_, _, bind)) = w.draw_group.as_ref() else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Tidewater vehicle spray"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: resolve,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None, // read-only: the fragments read it too
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &slot.group0, &[]);
        pass.set_bind_group(1, bind, &[]);
        let [drops, sprites] = w.counts;
        pass.set_pipeline(&programs.sprites);
        pass.draw(0..6, drops..drops + sprites);
        pass.set_pipeline(&programs.drops);
        pass.draw(0..6 * CLUSTER, 0..drops);
    }
}
