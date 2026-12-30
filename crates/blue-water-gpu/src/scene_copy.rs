//! Opaque scene copy for the original ocean shader. Depth remains reversed-Z
//! and sampleable, independently of JKA's linear-depth optical capture.

use crate::shader_host::{self, Stage};
use crate::under_mirror::{UnderMirror, UnderMirrorPipeline};

const SOURCE: &str = include_str!("scene_copy.slang");

/// The compiled part, for one sample count. It outlives a resize and can be built on a worker.
#[derive(Clone)]
pub struct SceneCopyPipelines {
    samples: u32,
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    color: wgpu::RenderPipeline,
    depth: wgpu::RenderPipeline,
    mirror: Option<UnderMirrorPipeline>,
}

impl SceneCopyPipelines {
    pub fn new(device: &wgpu::Device, samples: u32) -> Self {
        Self::with_format(device, samples, wgpu::TextureFormat::Rgba16Float)
    }

    fn with_format(device: &wgpu::Device, samples: u32, format: wgpu::TextureFormat) -> Self {
        let entry = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: samples > 1,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blue Water scene capture input"),
            entries: &[
                entry(0, wgpu::TextureSampleType::Float { filterable: false }),
                entry(1, wgpu::TextureSampleType::Depth),
            ],
        });
        let source = if samples > 1 {
            format!("#define DJK_SAMPLES {samples}\n{SOURCE}")
        } else {
            SOURCE.to_owned()
        };
        let module = |entry, stage| shader_host::module(device, &source, entry, stage);
        let vertex = module("vertex_main", Stage::Vertex);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Blue Water scene copy"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let color_targets = [Some(format.into())];
        let create_pipeline = |depth_only: bool| {
            let entry = if depth_only { "fragment_depth" } else { "fragment_main" };
            let fragment = module(entry, Stage::Fragment);
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Blue Water scene copy"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &vertex,
                    entry_point: Some("vertex_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &fragment,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: if depth_only { &[] } else { &color_targets },
                }),
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let color = create_pipeline(false);
        let depth = create_pipeline(true);
        Self { samples, format, layout, color, depth, mirror: None }
    }

    /// With the underside mirror (`SceneCopy::mirror`), for water the camera can be under.
    /// `scene` is the copied target's format: the copy of an 8-bit scene keeps it, which
    /// loses nothing and halves its color.
    pub fn with_mirror(device: &wgpu::Device, samples: u32, scene: wgpu::TextureFormat) -> Self {
        use wgpu::TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba16Float, Rgba8Unorm, Rgba8UnormSrgb};
        let format = match scene {
            Bgra8Unorm | Bgra8UnormSrgb | Rgba8Unorm | Rgba8UnormSrgb => scene,
            _ => Rgba16Float,
        };
        Self { mirror: Some(UnderMirrorPipeline::new(device)), ..Self::with_format(device, samples, format) }
    }

    /// Of the color copy.
    pub fn format(&self) -> wgpu::TextureFormat { self.format }
}

pub struct SceneCopy {
    /// Width, height and sample count of the scene it copies.
    pub key: (u32, u32, u32),
    pub color: wgpu::TextureView,
    pub depth: wgpu::TextureView,
    /// `SceneCopyPipelines::with_mirror`.
    pub mirror: Option<UnderMirror>,
    pipelines: SceneCopyPipelines,
}

impl SceneCopy {
    pub fn new(device: &wgpu::Device, width: u32, height: u32, samples: u32) -> Self {
        Self::with_pipelines(device, width, height, SceneCopyPipelines::new(device, samples))
    }

    pub fn with_pipelines(device: &wgpu::Device, width: u32, height: u32, pipelines: SceneCopyPipelines) -> Self {
        let target = |label, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let color = target(
            "Blue Water opaque color copy",
            pipelines.format,
        );
        let depth = target(
            "Blue Water opaque reversed depth copy",
            wgpu::TextureFormat::Depth32Float,
        );
        let mirror = pipelines.mirror.as_ref().map(|p| UnderMirror::new(device, p, (width, height), 2, &color, &depth));
        Self {
            mirror,
            key: (width, height, pipelines.samples),
            color,
            depth,
            pipelines,
        }
    }

    pub fn pipelines(&self) -> &SceneCopyPipelines { &self.pipelines }

    /// Resolution of `mirror`: scene pixels per pixel, along each axis. True when its views changed.
    pub fn set_mirror_divisor(&mut self, device: &wgpu::Device, divisor: u32) -> bool {
        let Some(pipeline) = self.pipelines.mirror.as_ref() else { return false };
        if self.mirror.as_ref().is_some_and(|mirror| mirror.divisor == divisor) { return false; }
        self.mirror = Some(UnderMirror::new(device, pipeline, (self.key.0, self.key.1), divisor, &self.color, &self.depth));
        true
    }

    /// Copy a scene of another sample count into the same textures: `pipelines` of the same format.
    pub fn set_pipelines(&mut self, pipelines: SceneCopyPipelines) {
        self.key.2 = pipelines.samples;
        self.pipelines = pipelines;
    }

    pub fn capture(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) {
        self.capture_impl(device, encoder, color, depth, false, None, 0);
    }

    /// `capture` limited to rows `top..` (the caller knows nothing above samples it).
    /// Rows above stay cleared: black color and reversed-Z far depth (no receiver).
    pub fn capture_rows(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        top: u32,
    ) {
        self.capture_impl(device, encoder, color, depth, false, None, top);
    }

    /// Resolve reversed depth without reading or writing scene color. The color
    /// view only fills the shared bind-group layout and is unused by this shader.
    /// In particular, the surface swapchain may not support TEXTURE_BINDING.
    pub fn capture_depth(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) {
        self.capture_impl(device, encoder, color, depth, true, None, 0);
    }

    /// GPU-authored DrawIndirect arguments: zero vertices when no copy is
    /// needed. Load the previous capture so a skipped draw has no effect.
    pub fn capture_indirect(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        args: &wgpu::Buffer,
    ) {
        self.capture_impl(device, encoder, color, depth, false, Some(args), 0);
    }

    fn capture_impl(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        depth_only: bool,
        indirect: Option<&wgpu::Buffer>,
        top: u32,
    ) {
        let input = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Blue Water scene copy input"),
            layout: &self.pipelines.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    // The depth-only pipeline never reads binding 0. Use our
                    // own guaranteed-sampleable color view as its placeholder
                    // instead of a potentially non-bindable swapchain image.
                    resource: wgpu::BindingResource::TextureView(if depth_only && self.key.2 == 1 {
                        &self.color
                    } else {
                        // Multisampled input layouts require a multisampled
                        // placeholder; the MSAA scene target is sampleable.
                        color
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
            ],
        });
        let color_attachment = [Some(wgpu::RenderPassColorAttachment {
            view: &self.color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: if indirect.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) },
                store: wgpu::StoreOp::Store,
            },
        })];
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Blue Water opaque scene copy"),
            color_attachments: if depth_only { &[] } else { &color_attachment },
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations {
                    load: if indirect.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(0.0) },
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(if depth_only {
            &self.pipelines.depth
        } else {
            &self.pipelines.color
        });
        pass.set_bind_group(0, &input, &[]);
        if top > 0 {
            if top >= self.key.1 { return; }
            pass.set_scissor_rect(0, top, self.key.0, self.key.1 - top);
        }
        if let Some(args) = indirect {
            pass.draw_indirect(args, 0);
        } else {
            pass.draw(0..3, 0..1);
        }
    }
}
