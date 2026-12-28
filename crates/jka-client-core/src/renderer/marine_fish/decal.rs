//! Fish shadows in water without Tidewater's lighting (stock water, lakes, Hybrid). That water's bed carries only
//! baked light, so the fish's shadow map is laid over the opaque scene through its depth, before the fish and the
//! water draw. Each caster's strength is the sun's part of the light where it swims.
//! Nothing here exists until a fish casts a shadow, and no world shader knows about it.
use super::MarineFish;
use crate::ocean::{DecalMap, FishShadowWindow, DECAL_FORMAT, OCEAN_UNITS_PER_METER as U};
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::slang_runtime::Stage;
use glam::{Mat4, Vec3};

const JOB: &str = "fish-shadow-decal";

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params { inverse_view_projection: [[f32; 4]; 4], window: FishShadowWindow, target: [f32; 4] }

/// Color format and samples of the scene.
type Key = (wgpu::TextureFormat, u32);

#[derive(Default)]
pub(super) struct ShadowDecal {
    gpu: Option<Gpu>,
    failed: Option<Key>,
    compiling: bool,
    /// This frame's map and its water plane.
    window: Option<(FishShadowWindow, f32)>,
}
struct Gpu {
    key: Key, map: DecalMap, layout: wgpu::BindGroupLayout, pipeline: wgpu::RenderPipeline,
    params: wgpu::Buffer, sampler: wgpu::Sampler, group: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}

impl MarineFish {
    /// After `prepare`. `to_sun`: the sun above the water; None where the shadows are Tidewater's or off.
    pub(in crate::renderer) fn prepare_decal(&mut self, device: &wgpu::Device, jobs: &mut PipelineJobManager, key: Key,
        to_sun: Option<Vec3>, eye: Vec3, forward: Vec3) {
        self.decal.window = None;
        let Some(to_sun) = to_sun else {
            if self.decal.compiling { jobs.cancel_slot(JOB, 0); }
            self.decal = Default::default();
            return;
        };
        let Some((plane, _)) = self.caster_plane.filter(|_| self.casts_shadows()) else { return };
        if self.decal.gpu.as_ref().is_none_or(|gpu| gpu.key != key) {
            if self.decal.failed == Some(key) { return; }
            let job = PipelineJobKey::new(JOB, 0, hash_config(&key));
            let built = jobs.take_ready::<Result<Gpu, String>>(job);
            self.decal.compiling = built.is_none();
            match built {
                Some(Ok(gpu)) => self.decal.gpu = Some(gpu),
                Some(Err(error)) => {
                    eprintln!("Fish shadows unavailable: {error}");
                    self.decal.failed = Some(key);
                    return;
                }
                None if jobs.is_failed(job) => { self.decal.failed = Some(key); return; }
                None => {
                    if !jobs.is_compiling(job) {
                        let device = device.clone();
                        jobs.request(job, "fish shadows", move || Gpu::new(&device, key));
                    }
                    return;
                }
            }
        }
        let eye = (eye - Vec3::Y * plane) / U;
        self.decal.window = FishShadowWindow::new(to_sun.to_array(), eye.to_array(), forward).map(|window| (window, plane));
    }

    /// Whether `draw_decal` has something to draw this frame.
    pub(in crate::renderer) fn decal_ready(&self) -> bool { self.decal.window.is_some() }

    /// Draws the map, then darkens `color` with it. In passes of its own: the scene depth is sampled here.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn draw_decal(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView, depth: &wgpu::TextureView, size: [u32; 2], view_projection: Mat4) {
        let Some((window, plane)) = self.decal.window else { return };
        self.prepare_shadows(device, queue, &window, plane, DECAL_FORMAT);
        let Some(gpu) = self.decal.gpu.as_ref() else { return };
        gpu.map.encode(encoder, |pass| self.draw_shadows(pass));
        let Some(gpu) = self.decal.gpu.as_mut() else { return };
        // Targets holding display values take the factor in display space.
        let linear = gpu.key.0.is_srgb() || gpu.key.0 == wgpu::TextureFormat::Rgba16Float || gpu.key.0 == wgpu::TextureFormat::Rg11b10Ufloat;
        queue.write_buffer(&gpu.params, 0, bytemuck::bytes_of(&Params {
            inverse_view_projection: view_projection.inverse().to_cols_array_2d(), window,
            target: [2.0 / size[0].max(1) as f32, 2.0 / size[1].max(1) as f32, plane, if linear { 1.0 } else { 1.0 / 2.2 }],
        }));
        if gpu.group.as_ref().is_none_or(|(view, _)| view != depth) {
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Fish shadow decal"), layout: &gpu.layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: gpu.params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(gpu.map.sampled()) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&gpu.sampler) },
            ] });
            gpu.group = Some((depth.clone(), group));
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Fish shadow decal"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: color, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, &gpu.group.as_ref().expect("bound above").1, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl Gpu {
    fn new(device: &wgpu::Device, key: Key) -> Result<Self, String> {
        let (format, samples) = key;
        let source = format!("// DJK_ROW_MAJOR\n{}{}\n{}", if samples > 1 { "#define DJK_MSAA_DEPTH\n" } else { "" },
            include_str!("../../shader_modules/slang/tidewater/djk_shared/tw_fish_shadow.slang"), include_str!("decal.slang"));
        let vertex = crate::renderer::compile_host_slang(device, &source, "vs_main", Stage::Vertex)?;
        let fragment = crate::renderer::compile_host_slang(device, &source, "fs_main", Stage::Fragment)?;
        let map = DecalMap::new(device)?;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let texture = |sample_type, multisampled| wgpu::BindingType::Texture { sample_type, multisampled, view_dimension: wgpu::TextureViewDimension::D2 };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Fish shadow decal"), entries: &[
            entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
            entry(1, texture(wgpu::TextureSampleType::Depth, samples > 1)),
            entry(2, texture(wgpu::TextureSampleType::Float { filterable: true }, false)),
            entry(3, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ] });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Fish shadow decal"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let blend = |src_factor, dst_factor| wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Fish shadow decal"), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &vertex, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &fragment, entry_point: Some("fs_main"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, write_mask: wgpu::ColorWrites::COLOR,
                    // scene * (1 - alpha)
                    blend: Some(wgpu::BlendState { color: blend(wgpu::BlendFactor::Zero, wgpu::BlendFactor::OneMinusSrcAlpha),
                        alpha: blend(wgpu::BlendFactor::Zero, wgpu::BlendFactor::One) }) })] }),
            primitive: Default::default(), depth_stencil: None,
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Fish shadow decal"), size: size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Fish shadow decal"), mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        match futures_lite::future::block_on(scope.pop()) {
            None => Ok(Self { key, map, layout, pipeline, params, sampler, group: None }),
            Some(error) => Err(error.to_string()),
        }
    }
}
