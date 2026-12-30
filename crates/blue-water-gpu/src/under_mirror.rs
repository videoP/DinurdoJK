//! `r_underwaterReflections` for the lakes and Tidewater: what the flat water plane mirrors on its underside, traced
//! once at r_waterReflectionResolution (under_mirror.slang). The water shaders used to march each wave's own ray through the
//! opaque depth copy; inside a shader of that size the march cost 1.1 ms (Tidewater) and 0.8 ms (lakes) at 1440p on
//! an RTX 3060. They now read this where the wave's ray would have gone.
//! Below full resolution the same pass traces the plane's top side, in the pixels that look down at it.
//! With planar reflections the underside comes from the renderer's capture instead of the trace.

use crate::{original_surface::SurfaceCamera, shader_host::{self, Stage}};

const SOURCE: &str = include_str!("under_mirror.slang");
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DISTANCE: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

/// The compiled part: it outlives a resize and can be built on a worker.
#[derive(Clone)]
pub struct UnderMirrorPipeline {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    planar_layout: wgpu::BindGroupLayout,
    planar: wgpu::RenderPipeline,
}

/// A planar capture of the pool's plane, seen from below.
#[derive(Clone, Copy)]
pub struct PlanarCapture<'a> {
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub layer: u32,
}

impl UnderMirrorPipeline {
    pub fn new(device: &wgpu::Device) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let texture = |sample_type| wgpu::BindingType::Texture {
            sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water underside mirror"),
            entries: &[
                entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                entry(1, texture(wgpu::TextureSampleType::Float { filterable: false })),
                entry(2, texture(wgpu::TextureSampleType::Depth)),
            ],
        });
        let planar_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water underside planar capture"),
            entries: &[
                entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                entry(3, wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false,
                }),
                entry(4, texture(wgpu::TextureSampleType::Depth)),
            ],
        });
        let vertex = shader_host::module(device, SOURCE, "vertex_main", Stage::Vertex);
        let create = |layout: &wgpu::BindGroupLayout, entry_point: &'static str| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("water underside mirror"), bind_group_layouts: &[Some(layout)], immediate_size: 0,
            });
            let fragment = shader_host::module(device, SOURCE, entry_point, Stage::Fragment);
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("water underside mirror"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &vertex, entry_point: Some("vertex_main"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: &fragment, entry_point: Some(entry_point), compilation_options: Default::default(),
                    targets: &[Some(COLOR.into()), Some(DISTANCE.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline = create(&layout, "fragment_main");
        let planar = create(&planar_layout, "planar_main");
        Self { layout, pipeline, planar_layout, planar }
    }
}

/// `UnderMirror::prepare` sides: what the water mirrors seen from below, and from above.
pub const UNDERSIDE: u32 = 1;
pub const TOP_SIDE: u32 = 2;

pub struct UnderMirror {
    /// Color times weight, and the weight.
    pub seen: wgpu::TextureView,
    /// Metres from the water to it.
    pub distance: wgpu::TextureView,
    camera: wgpu::Buffer,
    input: wgpu::BindGroup,
    pipelines: UnderMirrorPipeline,
    /// The capture it reads this frame instead of tracing, with the views its group binds.
    planar: Option<(wgpu::TextureView, wgpu::TextureView, wgpu::BindGroup)>,
    /// Scene pixels per pixel of the targets, along each axis.
    pub divisor: u32,
    /// This frame's camera is set and the water shaders read the result.
    ready: bool,
}

impl UnderMirror {
    pub fn new(device: &wgpu::Device, pipeline: &UnderMirrorPipeline, size: (u32, u32), divisor: u32, color: &wgpu::TextureView, depth: &wgpu::TextureView) -> Self {
        let target = |label, format| device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0.max(1).div_ceil(divisor), height: size.1.max(1).div_ceil(divisor), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        }).create_view(&Default::default());
        let camera = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water underside mirror camera"),
            size: std::mem::size_of::<SurfaceCamera>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let input = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water underside mirror"),
            layout: &pipeline.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: camera.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(color) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(depth) },
            ],
        });
        Self {
            seen: target("water underside mirror", COLOR),
            distance: target("water underside mirror distance", DISTANCE),
            camera, input, pipelines: pipeline.clone(), planar: None, divisor, ready: false,
        }
    }

    /// The camera of the pool it is in (`surface_camera`: metres, that pool's plane at y = 0) and the sides of
    /// that plane to trace (`UNDERSIDE` | `TOP_SIDE`); 0 or no camera skips the pass. `planar` replaces the trace.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, camera: Option<&SurfaceCamera>, sides: u32, planar: Option<PlanarCapture<'_>>) {
        let camera = camera.filter(|_| sides != 0);
        self.ready = camera.is_some();
        if let Some(camera) = camera {
            let padding = sides | self.divisor << 4 | planar.map_or(0, |planar| planar.layer) << 8;
            queue.write_buffer(&self.camera, 0, bytemuck::bytes_of(&SurfaceCamera { padding, ..*camera }));
        }
        let Some(planar) = planar.filter(|_| self.ready) else { self.planar = None; return };
        if self.planar.as_ref().is_none_or(|(color, depth, _)| color != planar.color || depth != planar.depth) {
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water underside planar capture"),
                layout: &self.pipelines.planar_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.camera.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(planar.color) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(planar.depth) },
                ],
            });
            self.planar = Some((planar.color.clone(), planar.depth.clone(), group));
        }
    }

    /// After the scene copy, before the water.
    pub fn encode(&self, encoder: &mut wgpu::CommandEncoder) {
        if !self.ready { return; }
        let target = |view| Some(wgpu::RenderPassColorAttachment {
            view, depth_slice: None, resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Water underside mirror"),
            color_attachments: &[target(&self.seen), target(&self.distance)],
            ..Default::default()
        });
        let (pipeline, input) = self.planar.as_ref()
            .map_or((&self.pipelines.pipeline, &self.input), |(_, _, group)| (&self.pipelines.planar, group));
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, input, &[]);
        pass.draw(0..3, 0..1);
    }
}
