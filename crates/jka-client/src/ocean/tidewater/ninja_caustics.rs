//! r_tidewaterCaustics 1: Fluid Ninja's lake caustics (`ninja_lake_caustics`,
//! private jka-ninja lake_wake.wgsl, as r_lakeUnderwaterCaustics) on submerged
//! geometry while the camera is underwater, in place of Tidewater's receiver
//! caustics. One fullscreen multiply over the resolved scene before the
//! waterline scene copy, so the underwater medium attenuates it. WGSL because
//! the private function ships as WGSL (`source_underwater.rs` precedent).
use super::*;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    /// Tidewater space: metres, Y up, pool plane at y = 0 (`surface_camera`).
    inverse_view_projection: [[f32; 4]; 4],
    camera: [f32; 4],
    /// Scene width, height, time (s), unused.
    size: [f32; 4],
}

struct Pipeline {
    key: (wgpu::TextureFormat, u32),
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

struct Resources {
    params: wgpu::Buffer,
    repeat: wgpu::Sampler,
    clamp: wgpu::Sampler,
    /// The wake inputs (`sim_on` false): never sampled.
    placeholder: wgpu::TextureView,
}

#[derive(Default)]
pub(super) struct NinjaCaustics {
    volume: Option<wgpu::TextureView>,
    failed: bool,
    pipeline: Option<Pipeline>,
    pipeline_failed: Option<(wgpu::TextureFormat, u32)>,
    resources: Option<Resources>,
    /// Last logged (wanted, camera underwater, volume ready).
    logged: Option<(bool, bool, bool)>,
    drawn_logged: bool,
}

impl NinjaCaustics {
    pub(super) fn wanted(settings: &TidewaterSettings) -> bool {
        jka_ninja::INCLUDED && settings.caustics >= 1
    }

    /// The caustics volume of the Ninja ocean inputs (as the lakes), loaded on
    /// first use; everything is dropped while the mode is off.
    pub(super) fn load(&mut self, wanted: bool, load: impl FnOnce(bool) -> Result<super::super::NinjaOceanAssets, String>) {
        if !wanted {
            self.volume = None;
            self.pipeline = None;
            self.resources = None;
            return;
        }
        if self.volume.is_some() || self.failed { return; }
        match load(true) {
            Ok(assets) => match assets.caustics {
                Some(view) => { self.volume = Some(view); eprintln!("[TIDEWATER] Fluid Ninja caustics volume loaded"); }
                None => { self.failed = true; eprintln!("[TIDEWATER] Fluid Ninja caustics volume not installed; keeping Tidewater caustics"); }
            },
            Err(e) => { self.failed = true; eprintln!("[TIDEWATER] Fluid Ninja inputs unavailable, keeping Tidewater caustics: {e}"); }
        }
    }

    pub(super) fn ready(&self) -> bool { self.volume.is_some() }

    /// One line per state change: why the Ninja caustics do or do not run.
    pub(super) fn log_state(&mut self, wanted: bool, submerged: bool) {
        let state = (wanted, submerged, self.ready());
        if self.logged != Some(state) {
            self.logged = Some(state);
            if wanted {
                eprintln!("[TIDEWATER] Ninja caustics: camera underwater {submerged}, volume ready {}, load failed {}", state.2, self.failed);
            }
        }
    }

    fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Option<&Pipeline> {
        let key = (format, samples);
        if self.pipeline.as_ref().is_some_and(|p| p.key != key) { self.pipeline = None; }
        if self.pipeline.is_none() && self.pipeline_failed != Some(key) {
            match build(device, format, samples) {
                Ok(p) => self.pipeline = Some(p),
                Err(e) => { self.pipeline_failed = Some(key); eprintln!("[TIDEWATER] Fluid Ninja caustics pass unavailable: {e}"); }
            }
        }
        self.pipeline.as_ref()
    }

    /// Multiply the caustics into `scene` (resolved, single-sample) for
    /// geometry below the camera pool's plane.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView, depth: &wgpu::TextureView, format: wgpu::TextureFormat, samples: u32,
        size: (u32, u32), inverse_view_projection: [[f32; 4]; 4], camera: [f32; 3], time: f32, debug: bool, gain: f32) {
        if self.volume.is_none() || self.pipeline(device, format, samples).is_none() { return; }
        let res = self.resources.get_or_insert_with(|| {
            let sampler = |mode| device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Tidewater Ninja caustics"),
                address_mode_u: mode, address_mode_v: mode,
                // W too: the caustics volume scrolls along W with time.
                address_mode_w: mode,
                mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            });
            Resources {
                params: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Tidewater Ninja caustics params"), size: std::mem::size_of::<Params>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
                }),
                repeat: sampler(wgpu::AddressMode::Repeat),
                clamp: sampler(wgpu::AddressMode::ClampToEdge),
                placeholder: device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("Tidewater Ninja caustics placeholder"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
                }).create_view(&Default::default()),
            }
        });
        queue.write_buffer(&res.params, 0, bytemuck::bytes_of(&Params {
            inverse_view_projection,
            camera: [camera[0], camera[1], camera[2], gain],
            size: [size.0.max(1) as f32, size.1.max(1) as f32, time, f32::from(debug)],
        }));
        let (Some(p), Some(volume)) = (self.pipeline.as_ref(), self.volume.as_ref()) else { return };
        use wgpu::BindingResource as B;
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Tidewater Ninja caustics"), layout: &p.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: res.params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: B::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 2, resource: B::TextureView(volume) },
                wgpu::BindGroupEntry { binding: 3, resource: B::Sampler(&res.repeat) },
                wgpu::BindGroupEntry { binding: 4, resource: B::TextureView(&res.placeholder) },
                wgpu::BindGroupEntry { binding: 5, resource: B::Sampler(&res.clamp) },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Tidewater Ninja caustics"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: scene, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&p.pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        if !self.drawn_logged {
            self.drawn_logged = true;
            eprintln!("[TIDEWATER] Ninja caustics pass drawn ({size:?}, {samples}x depth, {format:?})");
        }
    }
}

fn build(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Result<Pipeline, String> {
    let ninja = jka_ninja::lake_wake_wgsl().ok_or("Fluid Ninja is not in this build")?;
    let depth_type = if samples > 1 { "texture_depth_multisampled_2d" } else { "texture_depth_2d" };
    let source = format!("{ninja}\n{}", include_str!("ninja_caustics.wgsl").replace("DEPTH_TYPE", depth_type));
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Tidewater Ninja caustics"), source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let frag = wgpu::ShaderStages::FRAGMENT;
    let texture = |binding, sample_type, view_dimension, multisampled| wgpu::BindGroupLayoutEntry {
        binding, visibility: frag, ty: wgpu::BindingType::Texture { sample_type, view_dimension, multisampled }, count: None,
    };
    let sampler = |binding| wgpu::BindGroupLayoutEntry {
        binding, visibility: frag, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None,
    };
    let float = wgpu::TextureSampleType::Float { filterable: true };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Tidewater Ninja caustics"),
        entries: &[
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: frag,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            texture(1, wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2, samples > 1),
            texture(2, float, wgpu::TextureViewDimension::D3, false),
            sampler(3),
            texture(4, float, wgpu::TextureViewDimension::D2, false),
            sampler(5),
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Tidewater Ninja caustics"), bind_group_layouts: &[Some(&layout)], immediate_size: 0,
    });
    // 2x modulate (Quake's GL_DST_COLOR, GL_SRC_COLOR): scene = 2 * src * scene,
    // with the shader writing k / 2. A plain multiply clamps src to 1 on the
    // 8-bit scene target, which removed every brightening caustic (k > 1).
    let blend = wgpu::BlendState {
        color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Dst, dst_factor: wgpu::BlendFactor::Src, operation: wgpu::BlendOperation::Add },
        alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
    };
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Tidewater Ninja caustics"), layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vertex"), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fragment"), compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })] }),
        primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
    });
    match futures_lite::future::block_on(scope.pop()) {
        None => Ok(Pipeline { key: (format, samples), pipeline, layout }),
        Some(e) => Err(e.to_string()),
    }
}
