//! HOST APPROXIMATION (not a Fluid Ninja graph): a persistent white wake-foam
//! layer for the Ninja water windows. The Lake/Coast materials turn only the
//! sim's `|vx*vy|` scalar product and positive divergence into foam, which a
//! straight wake through calm host water barely produces (measured 2026-11-29:
//! drive 0.0009 two metres behind the player vs UE 0.156, whose level has
//! constant coastline-wave motion). This layer is written only by wet actor
//! points, drifts with the sim's own velocity and fades, so waves never paint it.
//!
//! One 512² RGBA16F pair (R = foam) per window: one compute dispatch A -> B and
//! a 2 MB copy back per frame, at most `MAX_STAMPS` stamps.

use crate::renderer::slang_source::{slang_file, SlangSource};

pub const MAX_STAMPS: usize = 64;
const SIZE: u32 = 512;
/// Seconds for foam to fade to 1/e.
const FADE_SECONDS: f32 = 4.0;
/// Per-second blend toward the 4-neighbour mean: old foam widens and softens.
const SPREAD_PER_S: f32 = 1.5;
/// Sim velocity unit -> drift cm/s (approximate: the Lake solver moves 3.4 cm per
/// 60 Hz tick per unit; foam drifts a little slower than the water it rides).
const DRIFT_CM_S: f32 = 150.0;

/// One stamp: centre (JKA cm x/y, the same frame as the window), radius cm, foam added per second.
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Stamp { pub centre_cm: [f32; 2], pub radius_cm: f32, pub rate: f32 }

/// The compiled part, so that a worker can build it.
#[derive(Clone)]
pub struct WakeFoamPipeline {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
}

impl WakeFoamPipeline {
    pub fn new(device: &wgpu::Device) -> Self {
        let tex = |binding| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Ninja wake foam"), entries: &[
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            tex(1),
            wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D2 }, count: None },
            tex(3),
            wgpu::BindGroupLayoutEntry { binding: 4, visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            wgpu::BindGroupLayoutEntry { binding: 5, visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }, count: None },
        ]});
        let module = SlangSource::new(slang_file!("passes/wake_foam")).compute(device, "main");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Ninja wake foam"),
            bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("Ninja wake foam"),
            layout: Some(&pl), module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        Self { layout, pipeline }
    }
}

pub struct WakeFoam {
    program: WakeFoamPipeline,
    textures: [wgpu::Texture; 2],
    views: [wgpu::TextureView; 2],
    params: wgpu::Buffer,
    stamps: wgpu::Buffer,
    sampler: wgpu::Sampler,
    zero_sim: wgpu::TextureView,
    previous_centre: Option<[f32; 2]>,
}

impl WakeFoam {
    pub fn new(device: &wgpu::Device, program: WakeFoamPipeline) -> Self {
        let texture = |label| device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label), size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST, view_formats: &[],
        });
        let textures = [texture("Ninja wake foam A"), texture("Ninja wake foam B")];
        let views = [textures[0].create_view(&Default::default()), textures[1].create_view(&Default::default())];
        let zero_sim = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Ninja wake foam no sim"), size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        }).create_view(&Default::default());
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false });
        Self {
            program, textures, views,
            params: buffer("Ninja wake foam params", 64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST),
            stamps: buffer("Ninja wake foam stamps", (MAX_STAMPS * 16) as u64, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Ninja wake foam"),
                mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() }),
            zero_sim, previous_centre: None,
        }
    }

    /// Forget all foam (window reset, map change). The next update starts clear.
    pub fn reset(&mut self) { self.previous_centre = None; }

    /// Current foam (R), window as passed to the last `update`. Always texture A,
    /// so consumers' cached bind groups stay valid.
    pub fn view(&self) -> &wgpu::TextureView { &self.views[0] }

    /// Advance one frame. `centre_cm`/`extent_cm` place the foam window (JKA x/y cm);
    /// `sim` = (velocity/density view, its centre cm, its extent cm) for drift.
    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        centre_cm: [f32; 2], extent_cm: f32, dt: f32, sim: Option<(&wgpu::TextureView, [f32; 2], f32)>, stamps: &[Stamp]) {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 };
        let count = stamps.len().min(MAX_STAMPS);
        // A cleared window samples nothing: put its previous frame far outside.
        let (previous, fade) = match self.previous_centre {
            Some(c) => (c, (-dt / FADE_SECONDS).exp()),
            None => ([centre_cm[0] + 4.0 * extent_cm, centre_cm[1]], 0.0),
        };
        let (sim_view, sim_centre, sim_inv, drift) = match sim {
            Some((v, c, e)) if e > 0.0 => (v, c, 1.0 / e, DRIFT_CM_S),
            _ => (&self.zero_sim, [0.0; 2], 0.0, 0.0),
        };
        let spread = 1.0 - (-dt * SPREAD_PER_S).exp();
        let params: [[f32; 4]; 4] = [[centre_cm[0], centre_cm[1], extent_cm, dt],
            [previous[0], previous[1], fade, count as f32], [sim_centre[0], sim_centre[1], sim_inv, drift],
            [spread, 0.0, 0.0, 0.0]];
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&params));
        if count > 0 { queue.write_buffer(&self.stamps, 0, bytemuck::cast_slice(&stamps[..count])); }
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Ninja wake foam"), layout: &self.program.layout, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: self.params.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.views[0]) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&self.views[1]) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(sim_view) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            wgpu::BindGroupEntry { binding: 5, resource: self.stamps.as_entire_binding() },
        ]});
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Ninja wake foam"), timestamp_writes: None });
        pass.set_pipeline(&self.program.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(SIZE.div_ceil(8), SIZE.div_ceil(8), 1);
        drop(pass);
        encoder.copy_texture_to_texture(self.textures[1].as_image_copy(), self.textures[0].as_image_copy(),
            wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 });
        self.previous_centre = Some(centre_cm);
    }
}

/// Horizontal speed (cm/s) of a tracked actor: its snapshot velocity, else the
/// last two recorded origins.
pub fn track_speed_cm_s(track: &jka_river::river_ninja::Track) -> f32 {
    let c = &track.current;
    let units = c.velocity_map_s.map(|v| v[0].hypot(v[1])).or_else(|| track.previous.and_then(|p| {
        let dt = (c.time_ms - p.time_ms) as f32 / 1000.0;
        (dt > 0.0).then(|| (c.origin_map[0] - p.origin_map[0]).hypot(c.origin_map[1] - p.origin_map[1]) / dt)
    })).unwrap_or(0.0);
    units * (100.0 / super::OCEAN_UNITS_PER_METER)
}

/// Foam stamp radius (cm) per wet point: `full`, less for a small fish or shot.
pub fn stamp_radius_cm(track: &jka_river::river_ninja::Track, full: f32) -> f32 {
    let c = &track.current;
    if c.kind != jka_river::river_ninja::ActorKind::Impact { return full; }
    (0.5 * (c.maxs_map[0] - c.mins_map[0]) * (4.0 / 3.0) * (100.0 / super::OCEAN_UNITS_PER_METER)).min(full)
}

/// Foam stamps for wet points of a moving actor: radius from the point's contact
/// band, rate from the actor's horizontal speed (walk ~ half, run = full).
pub fn stamp_rate(speed_cm_s: f32) -> f32 {
    if !speed_cm_s.is_finite() { return 0.0; }
    ((speed_cm_s - 60.0) / 400.0).clamp(0.0, 1.0) * 7.0
}
