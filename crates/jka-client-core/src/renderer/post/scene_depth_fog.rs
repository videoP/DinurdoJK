//! OpenJK BSP global fog from the scene's own depth buffer.
//!
//! GL applies this fog while it draws the world. The older in-scene pass
//! (`create_legacy_global_fog_pipeline`) reads the linear-depth prepass instead,
//! which draws the whole visible world a second time and needs the full post
//! uniform. This one needs neither. `Renderer::legacy_fog_needs_prepass` says
//! when the older pass is still required.
use crate::renderer::{pipeline_hash, Mat4, PipelineJobKey, PipelineJobManager};
use crate::slang_runtime::Stage;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    inverse_w_row: [f32; 4],
    color_depth: [f32; 4],
    curve: [f32; 4],
}

/// `Params::curve.y`.
pub(in crate::renderer) const CURVE_TABLE: f32 = 0.0;
pub(in crate::renderer) const CURVE_EXP2: f32 = 1.0;
pub(in crate::renderer) const CURVE_ADDED: f32 = 2.0;

/// Color attachment format as blended (UNORM alias of an sRGB target), its samples,
/// and those of the depth read: 1 for the water's opaque copy under MSAA.
type Key = (wgpu::TextureFormat, u32, u32);

struct Pipeline {
    key: Key,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

#[derive(Default)]
pub(in crate::renderer) struct SceneDepthFog {
    uniform: Option<wgpu::Buffer>,
    /// For a depth with the target's samples, and for a resolved one under MSAA.
    /// Both stay: which is read changes as water comes in and out of view.
    pipelines: [Option<Pipeline>; 2],
    /// Which of them this frame uses.
    current: usize,
    /// Bindings for the depth view they were made from.
    group: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    /// The shader did not compile: the prepass path takes over.
    failed: bool,
}

fn attachment_format(target: wgpu::TextureFormat) -> wgpu::TextureFormat {
    if target.is_srgb() { target.remove_srgb_suffix() } else { target }
}

fn is_float(format: wgpu::TextureFormat) -> bool {
    matches!(format, wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rg11b10Ufloat
        | wgpu::TextureFormat::Rgba32Float)
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

impl SceneDepthFog {
    pub fn failed(&self) -> bool { self.failed }

    /// Polls or queues the pipeline and writes this frame's parameters.
    /// `fog` is (display-space color, depthForOpaque, strength scale, `CURVE_*`);
    /// `water` also readies the
    /// pipeline for the water's opaque copy, before that is first on screen.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, jobs: &mut PipelineJobManager,
        target: wgpu::TextureFormat, samples: u32, depth: &wgpu::TextureView, water: bool,
        view_proj: Mat4, (color, depth_for_opaque, scale, curve): ([f32; 3], f32, f32, f32),
    ) {
        let format = attachment_format(target);
        self.current = usize::from(depth.texture().sample_count() != samples);
        for (slot, depth_samples) in [(0, samples), (1, 1)] {
            let key = (format, samples, depth_samples);
            if (slot != self.current && !(slot == 1 && water && samples > 1))
                || self.pipelines[slot].as_ref().is_some_and(|ready| ready.key == key) {
                continue;
            }
            let job = PipelineJobKey::new("scene-depth-fog", slot as u32, pipeline_hash(&key));
            if let Some(built) = jobs.take_ready::<Result<Pipeline, String>>(job) {
                match built {
                    Ok(pipeline) => {
                        self.pipelines[slot] = Some(pipeline);
                        self.group = None;
                    }
                    Err(error) => {
                        eprintln!("[FOG] scene-depth global fog failed, using the depth prepass: {error}");
                        self.failed = true;
                    }
                }
            } else if jobs.is_failed(job) {
                self.failed = true;
            } else {
                let device = device.clone();
                jobs.request(job, "scene-depth global fog", move || build(&device, key));
            }
        }
        let Some(pipeline) = self.pipelines[self.current].as_ref()
            .filter(|ready| (ready.key.0, ready.key.1) == (format, samples)) else { return };
        let size = depth.texture().size();
        let uniform = self.uniform.get_or_insert_with(|| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA scene-depth global fog"), size: size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        }));
        if self.group.as_ref().is_none_or(|(view, _)| view != depth) {
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("JKA scene-depth global fog"), layout: &pipeline.layout, entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                ],
            });
            self.group = Some((depth.clone(), group));
        }
        // Display-space targets blend the authored color as stored, like OpenJK's
        // framebuffer; float scenes hold linear light.
        let color = color.map(|c| {
            let c = c.clamp(0.0, 1.0);
            if is_float(target) { srgb_to_linear(c) } else { c }
        });
        let params = Params {
            inverse_w_row: view_proj.inverse().row(3).to_array(),
            color_depth: [color[0], color[1], color[2], depth_for_opaque.max(0.001)],
            curve: [scale, curve, 2.0 / size.width.max(1) as f32, 2.0 / size.height.max(1) as f32],
        };
        queue.write_buffer(uniform, 0, bytemuck::bytes_of(&params));
    }

    /// Fogs `target` in a pass of its own: the scene depth is sampled here, so it
    /// cannot stay attached. Returns whether it drew.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, size: [u32; 2]) -> bool {
        let texture = target.texture();
        let format = attachment_format(texture.format());
        let Some(pipeline) = self.pipelines[self.current].as_ref()
            .filter(|ready| (ready.key.0, ready.key.1) == (format, texture.sample_count())) else { return false };
        let Some((_, group)) = self.group.as_ref() else { return false };
        // The texture's format does not tell the view's: the swapchain image is
        // stored as UNORM and rendered through an sRGB view.
        let alias = (!is_float(format)).then(|| texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("JKA global fog display-space alias"), format: Some(format), ..Default::default()
        }));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("JKA scene-depth global fog"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: alias.as_ref().unwrap_or(target), depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        crate::renderer::diagnostics::tile_cost::scissor(&mut pass, size[0], size[1]);
        pass.set_pipeline(&pipeline.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
        true
    }
}

fn build(device: &wgpu::Device, key: Key) -> Result<Pipeline, String> {
    let (format, samples, depth_samples) = key;
    let msaa = if depth_samples > 1 { "#define DJK_MSAA_DEPTH\n" } else { "" };
    let source = format!("// DJK_ROW_MAJOR\n{msaa}{}", include_str!("scene_depth_fog.slang"));
    let vertex = crate::renderer::compile_host_slang(device, &source, "vs_main", Stage::Vertex)?;
    let fragment = crate::renderer::compile_host_slang(device, &source, "fs_main", Stage::Fragment)?;
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("JKA scene-depth global fog"), entries: &[
            entry(0, wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(size_of::<Params>() as u64),
            }),
            entry(1, wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth, multisampled: depth_samples > 1,
                view_dimension: wgpu::TextureViewDimension::D2,
            }),
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("JKA scene-depth global fog"), bind_group_layouts: &[Some(&layout)], immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("JKA scene-depth global fog"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &vertex, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &fragment, entry_point: Some("fs_main"), compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                // RB_FogPass / GL fog: dst.rgb = mix(dst.rgb, fog, amount).
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::SrcAlpha,
                        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                        operation: wgpu::BlendOperation::Add,
                    },
                    alpha: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::Zero,
                        dst_factor: wgpu::BlendFactor::One,
                        operation: wgpu::BlendOperation::Add,
                    },
                }),
                write_mask: wgpu::ColorWrites::COLOR,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    });
    match futures_lite::future::block_on(scope.pop()) {
        None => Ok(Pipeline { key, layout, pipeline }),
        Some(error) => Err(error.to_string()),
    }
}
