//! Draws the thunderstorm's lightning (`crate::thunderstorm`) over the finished scene: its light on what stands
//! under the open sky, its glow in the clouds and its channels. One pass, only on frames with a strike alight;
//! nothing exists on the GPU while no storm runs.
use super::Renderer;
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::slang_runtime::Stage;
use crate::thunderstorm::{BoltShape, ChannelPath, StormFrame, FLASH_SOURCES, MAX_BOLTS};
use glam::{Mat4, Vec3};
use std::sync::Arc;

const JOB: &str = "thunderstorm-lightning";
/// Draws of the light on a target that cannot be more than doubled in one.
const DOUBLINGS: u32 = 3;
/// A halo's ribbon joins every this many points of its channel: at a distance the points are pixels apart.
const HALO_STEP: usize = 8;
const VERTICES: u32 = 6;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BoltParams { anchor: [f32; 4], state: [f32; 4], color: [f32; 4] }

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    inverse_view_projection: [[f32; 4]; 4],
    view_projection: [[f32; 4]; 4],
    eye: [f32; 4],
    target: [f32; 4],
    roof: [f32; 4],
    land: [f32; 4],
    toward: [f32; 4],
    cloud_wind: [f32; 4],
    cloud: [f32; 4],
    flash_at: [[f32; 4]; FLASH_SOURCES],
    flash_color: [[f32; 4]; FLASH_SOURCES],
    bolts: [BoltParams; MAX_BOLTS],
}

/// One stretch of a channel, `BoltIn` in thunderstorm.slang.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Ribbon { a: [f32; 4], b: [f32; 4], tangent_a: [f32; 4], tangent_b: [f32; 4], timing: [f32; 4] }

/// Color format and samples of the scene.
type Key = (wgpu::TextureFormat, u32);

/// The clouds drawn in the sky, for how much of the glow each direction takes.
pub(in crate::renderer) enum CloudCover<'a> {
    /// Ponlai's cached cloud layers, with their shell's offset and height.
    Cached(&'a wgpu::TextureView, [f32; 4]),
    /// The same cover everywhere.
    Even(f32),
}

/// The view a strike is drawn in.
pub(in crate::renderer) struct StormView<'a> {
    pub size: [u32; 2],
    pub view_projection: Mat4,
    pub eye: Vec3,
    /// `RainSystem::sky_admission`.
    pub roof: (wgpu::TextureView, [f32; 4]),
    pub clouds: CloudCover<'a>,
}

#[derive(Default)]
pub(in crate::renderer) struct Thunderstorm {
    scene: Option<Arc<StormFrame>>,
    gpu: Option<Gpu>,
    failed: Option<Key>,
    compiling: bool,
}

struct Gpu {
    key: Key,
    layout: wgpu::BindGroupLayout,
    brighten: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    bolt: wgpu::RenderPipeline,
    params: wgpu::Buffer,
    sampler: wgpu::Sampler,
    no_clouds: wgpu::TextureView,
    /// With the depth, sky cover and clouds it was made for.
    group: Option<([wgpu::TextureView; 3], wgpu::BindGroup)>,
    /// The channels on the GPU, by slot of `Params::bolts`.
    bolts: [Option<(Arc<BoltShape>, wgpu::Buffer, u32)>; MAX_BOLTS],
}

impl Renderer {
    pub(in crate::renderer) fn set_storm_scene(&mut self, scene: Option<Arc<StormFrame>>) {
        self.thunderstorm.scene = scene;
    }
}

impl Thunderstorm {
    /// Builds the pipelines as soon as a storm runs, ahead of its first strike; without one all is freed.
    pub(in crate::renderer) fn prepare(&mut self, device: &wgpu::Device, jobs: &mut PipelineJobManager, key: Key) {
        if self.scene.is_none() {
            if self.compiling { jobs.cancel_slot(JOB, 0); }
            *self = Default::default();
            return;
        }
        if self.gpu.as_ref().is_some_and(|gpu| gpu.key == key) || self.failed == Some(key) { return; }
        let job = PipelineJobKey::new(JOB, 0, hash_config(&key));
        let built = jobs.take_ready::<Result<Gpu, String>>(job);
        self.compiling = built.is_none();
        match built {
            Some(Ok(gpu)) => self.gpu = Some(gpu),
            Some(Err(error)) => {
                eprintln!("Thunderstorm lightning unavailable: {error}");
                self.failed = Some(key);
            }
            None if jobs.is_failed(job) => self.failed = Some(key),
            None => {
                if !jobs.is_compiling(job) {
                    let device = device.clone();
                    jobs.request(job, "thunderstorm lightning", move || Gpu::new(&device, key));
                }
            }
        }
    }

    pub(in crate::renderer) fn scene(&self) -> Option<&StormFrame> { self.scene.as_deref() }

    /// Whether `draw` has something to draw this frame.
    pub(in crate::renderer) fn ready(&self, key: Key) -> bool {
        self.gpu.as_ref().is_some_and(|gpu| gpu.key == key) && self.scene.as_ref().is_some_and(|scene| !scene.dark())
    }

    /// In a pass of its own: the scene depth is sampled here.
    pub(in crate::renderer) fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView, depth: &wgpu::TextureView, view: StormView) {
        let (Some(gpu), Some(scene)) = (self.gpu.as_mut(), self.scene.as_ref()) else { return };
        let format = gpu.key.0;
        let float = matches!(format, wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rg11b10Ufloat);
        // Targets holding display values take the light in display space.
        let linear = float || format.is_srgb();
        let extend = |v: Vec3, w: f32| v.extend(w).to_array();
        let vertical = view.view_projection.row(1).truncate().length().max(1e-6);
        let (clouds, cloud_wind, cover) = match view.clouds {
            CloudCover::Cached(clouds, wind) => (clouds, wind, [1.0, 1.0]),
            CloudCover::Even(cover) => (&gpu.no_clouds, [0.0; 4], [0.0, cover]),
        };
        let mut params = Params {
            inverse_view_projection: view.view_projection.inverse().to_cols_array_2d(),
            view_projection: view.view_projection.to_cols_array_2d(),
            eye: extend(view.eye, 2.0 / (view.size[1].max(1) as f32 * vertical)),
            target: [2.0 / view.size[0].max(1) as f32, 2.0 / view.size[1].max(1) as f32,
                if linear { 1.0 } else { 1.0 / 2.2 }, if float { 64.0 } else { 1.0 }],
            roof: view.roof.1,
            land: extend(scene.land, 0.0),
            toward: extend(scene.toward, scene.cloud_base),
            cloud_wind,
            cloud: [cover[0], cover[1], scene.brightness, 0.0],
            flash_at: scene.flashes.map(|flash| extend(flash.at, flash.reach)),
            flash_color: scene.flashes.map(|flash| extend(flash.color, 0.0)),
            bolts: bytemuck::Zeroable::zeroed(),
        };
        // A channel keeps its slot, and its buffer, for the life of its strike.
        let mut drawn = [None; MAX_BOLTS];
        for (slot, held) in gpu.bolts.iter_mut().enumerate() {
            match held.as_ref().and_then(|(shape, ..)| scene.bolts.iter().position(|bolt| Arc::ptr_eq(&bolt.shape, shape))) {
                Some(index) => drawn[slot] = Some(index),
                None => *held = None,
            }
        }
        for (index, bolt) in scene.bolts.iter().enumerate() {
            if drawn.contains(&Some(index)) { continue; }
            let Some(slot) = drawn.iter().position(Option::is_none) else { break };
            let ribbons = ribbons(&bolt.shape, slot);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Lightning channel"),
                size: std::mem::size_of_val(ribbons.as_slice()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&ribbons));
            gpu.bolts[slot] = Some((Arc::clone(&bolt.shape), buffer, ribbons.len() as u32));
            drawn[slot] = Some(index);
        }
        for (slot, index) in drawn.iter().enumerate() {
            let Some(bolt) = index.map(|index| &scene.bolts[index]) else { continue };
            params.bolts[slot] = BoltParams {
                anchor: extend(bolt.anchor, bolt.cloud_base),
                state: [bolt.age, bolt.channel, bolt.branches, bolt.leader],
                color: extend(bolt.color, 0.0),
            };
        }
        queue.write_buffer(&gpu.params, 0, bytemuck::bytes_of(&params));

        let views = [depth, &view.roof.0, clouds];
        if gpu.group.as_ref().is_none_or(|(bound, _)| bound.iter().ne(views)) {
            let texture = wgpu::BindingResource::TextureView;
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Thunderstorm lightning"), layout: &gpu.layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: gpu.params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: texture(depth) },
                wgpu::BindGroupEntry { binding: 2, resource: texture(&view.roof.0) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&gpu.sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: texture(clouds) },
            ] });
            gpu.group = Some((views.map(Clone::clone), group));
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Thunderstorm lightning"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: color, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        pass.set_bind_group(0, &gpu.group.as_ref().expect("bound above").1, &[]);
        if scene.brightness > 0.0 {
            pass.set_pipeline(&gpu.brighten);
            pass.draw(0..3, 0..if float { 1 } else { DOUBLINGS });
            pass.set_pipeline(&gpu.glow);
            pass.draw(0..3, 0..1);
        }
        pass.set_pipeline(&gpu.bolt);
        for (_, buffer, count) in gpu.bolts.iter().flatten() {
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..VERTICES, 0..*count);
        }
    }
}

/// The channel's cores, and a halo along the main channel and its larger branches.
fn ribbons(shape: &BoltShape, slot: usize) -> Vec<Ribbon> {
    let mut out = Vec::new();
    for path in &shape.paths {
        lay(path, 1, slot as f32, &mut out);
        if path.main || path.points.len() > 4 * HALO_STEP { lay(path, HALO_STEP, slot as f32 + 0.5, &mut out); }
    }
    out
}

/// Joins every `step`th point. Neighbours share the direction at their joint, so the ribbon has no gaps there.
fn lay(path: &ChannelPath, step: usize, slot: f32, out: &mut Vec<Ribbon>) {
    let points: Vec<_> = path.points.iter().step_by(step).collect();
    let tangent = |i: usize| (points[(i + 1).min(points.len() - 1)].at - points[i.saturating_sub(1)].at).normalize_or(Vec3::Y);
    for i in 1..points.len() {
        let (a, b) = (points[i - 1], points[i]);
        out.push(Ribbon {
            a: a.at.extend(a.width).to_array(),
            b: b.at.extend(b.width).to_array(),
            tangent_a: tangent(i - 1).extend(a.strength).to_array(),
            tangent_b: tangent(i).extend(b.strength).to_array(),
            timing: [a.arrive, b.arrive, f32::from(u8::from(path.main)), slot],
        });
    }
}

impl Gpu {
    fn new(device: &wgpu::Device, key: Key) -> Result<Self, String> {
        let (format, samples) = key;
        let source = format!("// DJK_ROW_MAJOR\n{}{}", if samples > 1 { "#define DJK_MSAA_DEPTH\n" } else { "" },
            include_str!("thunderstorm.slang"));
        let module = |entry, stage| crate::renderer::compile_host_slang(device, &source, entry, stage);
        let (screen, bolt) = (module("vs_screen", Stage::Vertex)?, module("vs_bolt", Stage::Vertex)?);
        let (fs_brighten, fs_glow, fs_bolt) = (module("fs_brighten", Stage::Fragment)?,
            module("fs_glow", Stage::Fragment)?, module("fs_bolt", Stage::Fragment)?);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let texture = |sample_type, view_dimension, multisampled| wgpu::BindingType::Texture { sample_type, view_dimension, multisampled };
        let float = |filterable| wgpu::TextureSampleType::Float { filterable };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Thunderstorm lightning"), entries: &[
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT,
                wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
            entry(1, fragment, texture(wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2, samples > 1)),
            entry(2, fragment, texture(float(false), wgpu::TextureViewDimension::D2, false)),
            entry(3, fragment, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(4, fragment, texture(float(true), wgpu::TextureViewDimension::D2Array, false)),
        ] });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Thunderstorm lightning"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let blend = |src_factor, dst_factor| wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
        let pipeline = |vertex: &wgpu::ShaderModule, vertex_entry, fragment: &wgpu::ShaderModule, fragment_entry,
            buffers: &[Option<wgpu::VertexBufferLayout>], source_factor| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Thunderstorm lightning"), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: vertex, entry_point: Some(vertex_entry), compilation_options: Default::default(), buffers },
            fragment: Some(wgpu::FragmentState { module: fragment, entry_point: Some(fragment_entry), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, write_mask: wgpu::ColorWrites::COLOR,
                    // scene * value + scene, or value + scene
                    blend: Some(wgpu::BlendState { color: blend(source_factor, wgpu::BlendFactor::One),
                        alpha: blend(wgpu::BlendFactor::Zero, wgpu::BlendFactor::One) }) })] }),
            primitive: Default::default(), depth_stencil: None,
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
        let ribbon = [Some(wgpu::VertexBufferLayout { array_stride: size_of::<Ribbon>() as u64,
            step_mode: wgpu::VertexStepMode::Instance, attributes: &attributes })];
        let brighten = pipeline(&screen, "vs_screen", &fs_brighten, "fs_brighten", &[], wgpu::BlendFactor::Dst);
        let glow = pipeline(&screen, "vs_screen", &fs_glow, "fs_glow", &[], wgpu::BlendFactor::One);
        let bolt = pipeline(&bolt, "vs_bolt", &fs_bolt, "fs_bolt", &ribbon, wgpu::BlendFactor::One);
        let params = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Thunderstorm lightning"), size: size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Thunderstorm clouds"),
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        // Bound, never read, while no cached clouds are drawn.
        let no_clouds = device.create_texture(&wgpu::TextureDescriptor { label: Some("Thunderstorm without clouds"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] })
            .create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        match futures_lite::future::block_on(scope.pop()) {
            None => Ok(Self { key, layout, brighten, glow, bolt, params, sampler, no_clouds, group: None, bolts: Default::default() }),
            Some(error) => Err(error.to_string()),
        }
    }
}
