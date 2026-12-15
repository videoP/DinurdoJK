//! Presentation-only lens shared by live gameplay and standard advanced photos.
//! Full-sphere photo cube faces deliberately bypass this pass.
use super::{Camera, Renderer, PipelineJobKey, pipeline_hash, ui_slang::UiShader};
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, Debug)]
pub(super) struct Lens {
    mode: u8,
    strength: f32,
    source: [f32; 2], // tangent of rectilinear half-FOV
    output: [f32; 2], // lens plane half extents, equal scale in both axes
}
impl Lens {
    fn new(mode: u8, strength: f32, source: [f32; 2]) -> Self {
        let [x, y] = source;
        let aspect = x / y;
        let lon = x.atan();
        // Panini retains its original distance parameter. For angular lenses,
        // scale the perspective tangent plane before projecting and undo that
        // scale afterward. This continuously tends to perspective at zero and
        // gives the original full angular projection at one. The shader uses
        // the exact inverse, so neither a second sample nor a solve is needed.
        let half_x = if strength <= 1e-6 {
            x
        } else {
            match mode {
                1 => (strength + 1.0) * lon.sin() / (strength + lon.cos()),
                2 => (strength * x.hypot(y)).atan() / strength
                    * aspect / (1.0 + aspect*aspect).sqrt(),
                // Largest uniform rectangle inside the source frustum in
                // scaled angular coordinates; the corner determines the crop.
                3 => {
                    let (mut lo, mut hi) = (0.0, (strength * x).atan());
                    for _ in 0..20 {
                        let mid = (lo + hi) * 0.5;
                        if mid / aspect <= (strength * y * mid.cos()).atan() { lo = mid; }
                        else { hi = mid; }
                    }
                    lo / strength
                }
                _ => x,
            }
        };
        Self { mode, strength, source, output: [half_x, half_x / aspect] }
    }

    /// Forward version of the shader's inverse lens; used exclusively by
    /// world-anchored 2D markers, not gameplay traces or the static HUD.
    pub(super) fn forward(self, ndc: [f32; 2]) -> [f32; 2] {
        let k = self.strength;
        if self.mode == 0 || k <= 1e-6 { return ndc; }
        let x = ndc[0] * self.source[0];
        let y = ndc[1] * self.source[1];
        let p = match self.mode {
            1 => {
                let lon = x.atan();
                let lat = (y / (1.0+x*x).sqrt()).atan();
                let s = (k + 1.0) / (k + lon.cos());
                [s * lon.sin(), s * lat.tan()]
            }
            2 => {
                let r = k * x.hypot(y);
                let s = if r > 1e-6 { r.atan()/r } else { 1.0 };
                [s*x, s*y]
            }
            3 => {
                let sx = k*x;
                [sx.atan()/k, (k*y/(1.0+sx*sx).sqrt()).atan()/k]
            }
            _ => [x,y],
        };
        [p[0] / self.output[0], p[1] / self.output[1]]
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params { extents: [f32;4], lens: [f32;4] }
struct Target { view: wgpu::TextureView, group: wgpu::BindGroup, size: [u32;2] }
pub(super) struct ProjectionGpu {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    target: Option<Target>,
}
impl ProjectionGpu {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("View projection layout"), entries: &[
                super::texture_entry(0), super::sampler_entry(1),
                super::uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("View projection pipeline layout"), bind_group_layouts: &[Some(&layout)], immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("View projection"), source: wgpu::ShaderSource::Wgsl(include_str!("view_projection.wgsl").into()),
        });
        let pipeline = UiShader::ViewProjection.render(device, &wgpu::RenderPipelineDescriptor {
            label: Some("View projection"), layout: Some(&pl),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs_main"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("View projection parameters"), contents: bytemuck::bytes_of(&Params { extents: [0.0;4], lens: [0.0;4] }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("View projection linear sampler"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default()
        });
        Self { format, pipeline, layout, uniform, sampler, target: None }
    }
    fn resize(&mut self, device: &wgpu::Device, size: [u32;2]) {
        if self.target.as_ref().is_some_and(|t| t.size == size) { return; }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Unwarped view projection scene"), size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("View projection source"), layout: &self.layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: self.uniform.as_entire_binding() },
            ],
        });
        self.target = Some(Target { view, group, size });
    }
    pub(super) fn source_view(&self) -> Option<&wgpu::TextureView> { self.target.as_ref().map(|t| &t.view) }
    pub(super) fn encode(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, destination: &wgpu::TextureView, lens: Lens) {
        let Some(target) = &self.target else { return; };
        let params = Params { extents: [lens.source[0],lens.source[1],lens.output[0],lens.output[1]], lens: [f32::from(lens.mode),lens.strength,0.0,0.0] };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("View projection lens"), color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: destination, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &target.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
impl Renderer {
    pub(super) fn prepare_view_projection(&mut self, camera: &Camera, width: u32, height: u32) -> Option<Lens> {
        let (mode, strength) = self.scene_post_effects.map_or((0, 0.0), |p| (p.view_projection.min(3), p.view_projection_strength.clamp(0.0,1.0)));
        if mode == 0 || strength <= 1e-6 {
            if let Some(gpu) = self.view_projection_gpu.as_mut() { gpu.target = None; }
            return None;
        }
        if self.asset_preview_mode || self.ui_state.frontend_main_scene
            || self.studio_world_viewport.is_some() || camera.has_photo_tile() { return None; }
        let format = self.config.format;
        // The normal SDR/HDR display formats are filterable; do not silently
        // create an invalid pipeline on exotic low-bit-depth surfaces.
        if !matches!(format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb |
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb | wgpu::TextureFormat::Rgba16Float) { return None; }
        if self.view_projection_gpu.as_ref().is_none_or(|gpu| gpu.format != format) {
            let key = PipelineJobKey::new("view-projection", 0, pipeline_hash(&format));
            if self.photo_capture_active {
                // Advanced screenshots run on their own capture worker. They
                // must never silently capture a regular frame while compiling.
                self.view_projection_gpu = Some(ProjectionGpu::new(&self.device, format));
            } else if let Some(gpu) = self.pipeline_jobs.take_ready::<ProjectionGpu>(key) {
                self.view_projection_gpu = Some(gpu);
            } else {
                let device = self.device.clone();
                self.pipeline_jobs.request(key, "View projection", move || ProjectionGpu::new(&device, format));
                return None;
            }
        }
        self.view_projection_gpu.as_mut()?.resize(&self.device, [self.config.width.max(1), self.config.height.max(1)]);
        let y = (camera.fov_y_for_viewport(width, height)*0.5).tan();
        let x = y * width.max(1) as f32 / height.max(1) as f32;
        Some(Lens::new(mode, strength, [x,y]))
    }
}
