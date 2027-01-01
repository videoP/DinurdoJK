//! Drawn looks over the finished scene, before the HUD (`r_stylize`).
//!
//! A pass of its own: the final post shader is specialized per set of active
//! effects, so a look inside it would multiply every one of those programs.
//! Off owns no texture and compiles nothing. Each look is its own program,
//! compiled in the background the first time it is picked; its settings are uniforms.
//! Lines read the depth the scene already wrote, so no prepass is requested.
use crate::renderer::{pipeline_hash, ui::StylizeLook, Camera, PipelineJobKey, PipelineJobManager, Renderer};
use crate::slang_runtime::Stage;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    output: [f32; 4],
    depth: [f32; 4],
    ink: [f32; 4],
    look: [f32; 4],
}

/// Output format, look, and whether the scene depth is multisampled.
type Key = (wgpu::TextureFormat, StylizeLook, bool);

struct Pipeline {
    key: Key,
    layout: wgpu::BindGroupLayout,
    /// Reads the scene and writes the squares (`fs_squares`): a flattened patch for
    /// Ukiyo-e, a finished square for Pixelated.
    squares: wgpu::RenderPipeline,
    /// Reads the squares and writes the look (`fs_main`).
    pipeline: wgpu::RenderPipeline,
}

/// Pixelated keeps the output's format, so the squares come out as they went in.
fn squares_format((format, look, _): Key) -> wgpu::TextureFormat {
    if look == StylizeLook::UkiyoE { wgpu::TextureFormat::Rgba16Float } else { format }
}

struct Target {
    view: wgpu::TextureView,
    size: [u32; 2],
    format: wgpu::TextureFormat,
}

#[derive(Default)]
pub(in crate::renderer) struct Stylize {
    /// One per look, so switching back does not compile again.
    pipelines: [Option<Pipeline>; 2],
    uniform: Option<wgpu::Buffer>,
    sampler: Option<wgpu::Sampler>,
    /// The finished scene, which the pass reads.
    target: Option<Target>,
    /// What the first pass writes (`Pipeline::squares`).
    squares: Option<Target>,
    /// Bindings for this look and the depth view they were made from: reading the
    /// scene, and reading the squares.
    group: Option<(Key, wgpu::TextureView, [wgpu::BindGroup; 2])>,
    /// This program did not compile; the scene stays as it is.
    failed: Option<Key>,
    current: usize,
}

impl Stylize {
    fn release(&mut self) {
        self.target = None;
        self.squares = None;
        self.group = None;
    }

    pub fn source_view(&self) -> Option<&wgpu::TextureView> {
        self.target.as_ref().map(|target| &target.view)
    }

    /// Polls or queues the program. `wait` builds it here: a photo must not
    /// silently miss the look.
    fn ready(&mut self, device: &wgpu::Device, jobs: &mut PipelineJobManager, key: Key, wait: bool) -> bool {
        self.current = usize::from(key.1 == StylizeLook::UkiyoE);
        if self.pipelines[self.current].as_ref().is_some_and(|ready| ready.key == key) { return true; }
        if self.failed == Some(key) { return false; }
        let job = PipelineJobKey::new("stylize", self.current as u32, pipeline_hash(&key));
        let built = if wait {
            Some(build(device, key))
        } else if let Some(built) = jobs.take_ready::<Result<Pipeline, String>>(job) {
            Some(built)
        } else if jobs.is_failed(job) {
            Some(Err("the compile job failed".to_owned()))
        } else {
            let device = device.clone();
            jobs.request(job, "Stylized look", move || build(&device, key));
            None
        };
        match built {
            Some(Ok(pipeline)) => {
                self.pipelines[self.current] = Some(pipeline);
                self.group = None;
                true
            }
            Some(Err(error)) => {
                eprintln!("[STYLIZE] {:?} is unavailable: {error}", key.1);
                self.failed = Some(key);
                false
            }
            None => false,
        }
    }

    fn resize(&mut self, device: &wgpu::Device, size: [u32; 2], key: Key, squares: [u32; 2]) {
        let fits = |target: &Option<Target>, size, format| target.as_ref().is_some_and(|target| target.size == size && target.format == format);
        let create = |label, size: [u32; 2], format| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            Some(Target { view: texture.create_view(&Default::default()), size, format })
        };
        if !fits(&self.target, size, key.0) {
            self.target = create("JKA stylized look source", size, key.0);
            self.group = None;
        }
        if !fits(&self.squares, squares, squares_format(key)) {
            self.squares = create("JKA stylized look squares", squares, squares_format(key));
            self.group = None;
        }
    }

    /// Draws the look from `source_view` into `destination`.
    pub fn draw(
        &mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView, destination: &wgpu::TextureView,
    ) {
        let (Some(pipeline), Some(target), Some(squares), Some(uniform), Some(sampler)) = (
            self.pipelines[self.current].as_ref(), self.target.as_ref(), self.squares.as_ref(), self.uniform.as_ref(), self.sampler.as_ref(),
        ) else { return };
        if self.group.as_ref().is_none_or(|(key, view, _)| *key != pipeline.key || view != depth) {
            let bind = |source: &wgpu::TextureView| device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("JKA stylized look"), layout: &pipeline.layout, entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(source) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(depth) },
                ],
            });
            self.group = Some((pipeline.key, depth.clone(), [bind(&target.view), bind(&squares.view)]));
        }
        let Some((_, _, [read_scene, read_squares])) = self.group.as_ref() else { return };
        let mut draw = |label, view: &wgpu::TextureView, pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };
        draw("JKA stylized look squares", &squares.view, &pipeline.squares, read_scene);
        draw("JKA stylized look", destination, &pipeline.pipeline, read_squares);
    }
}

impl Renderer {
    /// Whether this frame gets a look. The scene must then resolve into
    /// `stylize.source_view()`, and `stylize.draw` finishes it.
    pub(in crate::renderer) fn prepare_stylize(&mut self, camera: &Camera) -> bool {
        let settings = self.scene_post_effects.map_or_else(Default::default, |effects| effects.stylize);
        if settings.look() == StylizeLook::Off {
            self.stylize.release();
            return false;
        }
        // Heat colors carry meaning, and photo tiles would each get their own
        // pixel grid and paper. The rest follows the view projection.
        if self.thermal_vision != 0 || self.world.is_none() || self.asset_preview_mode
            || self.ui_state.frontend_main_scene || self.studio_world_viewport.is_some()
            || camera.has_photo_tile() { return false; }
        let format = self.config.format;
        if !matches!(format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb |
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb | wgpu::TextureFormat::Rgba16Float) { return false; }
        let depth = self.targets.depth_view.texture();
        let key = (format, settings.look(), depth.sample_count() > 1);
        let depth_size = [depth.width() as f32, depth.height() as f32];
        if !self.stylize.ready(&self.device, &mut self.pipeline_jobs, key, self.photo_capture_active) { return false; }
        let size = [self.config.width.max(1), self.config.height.max(1)];
        let (width, height) = (size[0] as f32, size[1] as f32);
        // Sizes are given at 1080p, so a look does not change with the resolution.
        let scale = height / 1080.0;
        let pixelated = settings.look() == StylizeLook::Pixelated;
        let cell = (settings.pixel_size.clamp(1.0, 16.0) * scale).round().max(1.0);
        let brush = 1.5 * settings.brush.clamp(0.0, 2.0) * scale;
        // Pixelated: a texel per square. Ukiyo-e: strokes of two pixels and more lose nothing at half resolution: there
        // the nine samples, two pixels apart, each average the 2x2 around them.
        let shrink = if pixelated { cell as u32 } else if brush > 1.9 { 2 } else { 1 };
        let squares = size.map(|n| n.div_ceil(shrink));
        self.stylize.resize(&self.device, size, key, squares);
        // The demo's own strengths per look; the settings scale them.
        let (palette, outline) = if pixelated { (1.0, 0.5) } else { (0.85, 1.0) };
        let line = 1.6 * (0.0014 * height).max(1.0);
        let params = Params {
            output: [width, height, 1.0 / width, 1.0 / height],
            depth: [depth_size[0], depth_size[1], camera.near_distance(), if pixelated { line.max(cell) } else { line }],
            ink: [
                palette * settings.palette.clamp(0.0, 1.0), settings.dither.clamp(0.0, 1.0),
                (outline * settings.outline.clamp(0.0, 2.0)).min(1.0),
                f32::from(u8::from(format.is_srgb() || format == wgpu::TextureFormat::Rgba16Float)),
            ],
            look: [
                if pixelated { cell } else { brush }, settings.paper.clamp(0.0, 1.0),
                1.0 / squares[0] as f32, 1.0 / squares[1] as f32,
            ],
        };
        let device = &self.device;
        let uniform = self.stylize.uniform.get_or_insert_with(|| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA stylized look"), size: size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        }));
        self.queue.write_buffer(uniform, 0, bytemuck::bytes_of(&params));
        self.stylize.sampler.get_or_insert_with(|| device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("JKA stylized look"), mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear, ..Default::default()
        }));
        true
    }
}

fn build(device: &wgpu::Device, key: Key) -> Result<Pipeline, String> {
    let (format, look, msaa) = key;
    let look = if look == StylizeLook::UkiyoE { "#define DJK_UKIYOE\n" } else { "#define DJK_PIXELATED\n" };
    let depth = if msaa { "#define DJK_MSAA_DEPTH\n" } else { "" };
    let source = format!("{look}{depth}{}", include_str!("stylize.slang"));
    let vertex = crate::renderer::compile_host_slang(device, &source, "vs_main", Stage::Vertex)?;
    let fragment = crate::renderer::compile_host_slang(device, &source, "fs_main", Stage::Fragment)?;
    let squares = crate::renderer::compile_host_slang(device, &source, "fs_squares", Stage::Fragment)?;
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None,
    };
    let texture = |sample_type, multisampled| wgpu::BindingType::Texture {
        sample_type, multisampled, view_dimension: wgpu::TextureViewDimension::D2,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("JKA stylized look"), entries: &[
            entry(0, wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(size_of::<Params>() as u64),
            }),
            entry(1, texture(wgpu::TextureSampleType::Float { filterable: true }, false)),
            entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(3, texture(wgpu::TextureSampleType::Depth, msaa)),
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("JKA stylized look"), bind_group_layouts: &[Some(&layout)], immediate_size: 0,
    });
    let create = |module: &wgpu::ShaderModule, entry, format| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("JKA stylized look"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &vertex, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module, entry_point: Some(entry), compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    });
    let pipeline = create(&fragment, "fs_main", format);
    let squares = create(&squares, "fs_squares", squares_format(key));
    match futures_lite::future::block_on(scope.pop()) {
        None => Ok(Pipeline { key, layout, squares, pipeline }),
        Some(error) => Err(error.to_string()),
    }
}
