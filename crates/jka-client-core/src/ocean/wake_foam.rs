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

pub const MAX_STAMPS: usize = 64;
const SIZE: u32 = 512;
/// Seconds for foam to fade to 1/e.
const FADE_SECONDS: f32 = 4.0;
/// Per-second blend toward the 4-neighbour mean: old foam widens and softens.
const SPREAD_PER_S: f32 = 1.5;
/// Sim velocity unit -> drift cm/s (approximate: the Lake solver moves 3.4 cm per
/// 60 Hz tick per unit; foam drifts a little slower than the water it rides).
const DRIFT_CM_S: f32 = 150.0;

const SHADER: &str = r"
struct FoamParams {
    window: vec4<f32>,   // centre cm (JKA x/y), extent cm, frame seconds
    previous: vec4<f32>, // previous centre cm, fade factor, stamp count
    sim: vec4<f32>,      // sim centre cm, 1 / sim extent cm, drift cm/s per unit (0 = none)
    extra: vec4<f32>,    // x: neighbour blend this frame
};
@group(0) @binding(0) var<uniform> p: FoamParams;
@group(0) @binding(1) var previous_foam: texture_2d<f32>;
@group(0) @binding(2) var out_foam: texture_storage_2d<rgba16float, write>;
@group(0) @binding(3) var sim_vd: texture_2d<f32>;
@group(0) @binding(4) var linear_clamp: sampler;
@group(0) @binding(5) var<storage, read> stamps: array<vec4<f32>>; // centre cm, radius cm, foam per second

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(out_foam);
    if id.x >= size.x || id.y >= size.y { return; }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
    let world = p.window.xy + (uv - 0.5) * p.window.z;
    var velocity = vec2<f32>(0.0);
    if p.sim.w > 0.0 {
        let suv = (world - p.sim.xy) * p.sim.z + 0.5;
        if all(suv > vec2<f32>(0.0)) && all(suv < vec2<f32>(1.0)) {
            velocity = textureSampleLevel(sim_vd, linear_clamp, suv, 0.0).rg;
        }
    }
    // Semi-Lagrangian: take the foam that drifted here, in the previous window frame.
    let source = world - velocity * p.sim.w * p.window.w;
    let puv = (source - p.previous.xy) / p.window.z + 0.5;
    var foam = 0.0;
    if all(puv > vec2<f32>(0.0)) && all(puv < vec2<f32>(1.0)) {
        let texel = 1.0 / vec2<f32>(size);
        let c = textureSampleLevel(previous_foam, linear_clamp, puv, 0.0).r;
        let around = 0.25 * (textureSampleLevel(previous_foam, linear_clamp, puv + vec2<f32>(texel.x, 0.0), 0.0).r
            + textureSampleLevel(previous_foam, linear_clamp, puv - vec2<f32>(texel.x, 0.0), 0.0).r
            + textureSampleLevel(previous_foam, linear_clamp, puv + vec2<f32>(0.0, texel.y), 0.0).r
            + textureSampleLevel(previous_foam, linear_clamp, puv - vec2<f32>(0.0, texel.y), 0.0).r);
        foam = mix(c, around, p.extra.x) * p.previous.z;
    }
    for (var i = 0u; i < u32(p.previous.w); i++) {
        let s = stamps[i];
        let d = distance(world, s.xy);
        foam += s.w * p.window.w * (1.0 - smoothstep(0.35 * s.z, s.z, d));
    }
    textureStore(out_foam, vec2<i32>(id.xy), vec4<f32>(min(foam, 1.25), 0.0, 0.0, 1.0));
}";

/// One stamp: centre (JKA cm x/y, the same frame as the window), radius cm, foam added per second.
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Stamp { pub centre_cm: [f32; 2], pub radius_cm: f32, pub rate: f32 }

pub struct WakeFoam {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
    textures: [wgpu::Texture; 2],
    views: [wgpu::TextureView; 2],
    params: wgpu::Buffer,
    stamps: wgpu::Buffer,
    sampler: wgpu::Sampler,
    zero_sim: wgpu::TextureView,
    previous_centre: Option<[f32; 2]>,
}

impl WakeFoam {
    pub fn new(device: &wgpu::Device) -> Self {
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
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("Ninja wake foam"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Ninja wake foam"),
            bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("Ninja wake foam"),
            layout: Some(&pl), module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false });
        Self {
            layout, pipeline, textures, views,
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
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Ninja wake foam"), layout: &self.layout, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: self.params.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.views[0]) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&self.views[1]) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(sim_view) },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            wgpu::BindGroupEntry { binding: 5, resource: self.stamps.as_entire_binding() },
        ]});
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Ninja wake foam"), timestamp_writes: None });
        pass.set_pipeline(&self.pipeline);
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

/// Foam stamps for wet points of a moving actor: radius from the point's contact
/// band, rate from the actor's horizontal speed (walk ~ half, run = full).
pub fn stamp_rate(speed_cm_s: f32) -> f32 {
    if !speed_cm_s.is_finite() { return 0.0; }
    ((speed_cm_s - 60.0) / 400.0).clamp(0.0, 1.0) * 7.0
}
