//! `r_underwaterReflections` for the lakes and Tidewater: what the flat water plane mirrors on its underside, traced
//! once at half resolution (under_mirror.slang). The water shaders used to march each wave's own ray through the
//! opaque depth copy; inside a shader of that size the march cost 1.1 ms (Tidewater) and 0.8 ms (lakes) at 1440p on
//! an RTX 3060. They now read this where the wave's ray would have gone.

use crate::{original_surface::SurfaceCamera, shader_host::{self, Stage}};

const SOURCE: &str = include_str!("under_mirror.slang");
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DISTANCE: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

/// The compiled part: it outlives a resize and can be built on a worker.
#[derive(Clone)]
pub struct UnderMirrorPipeline {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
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
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water underside mirror"), bind_group_layouts: &[Some(&layout)], immediate_size: 0,
        });
        let vertex = shader_host::module(device, SOURCE, "vertex_main", Stage::Vertex);
        let fragment = shader_host::module(device, SOURCE, "fragment_main", Stage::Fragment);
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("water underside mirror"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &vertex, entry_point: Some("vertex_main"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &fragment, entry_point: Some("fragment_main"), compilation_options: Default::default(),
                targets: &[Some(COLOR.into()), Some(DISTANCE.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { layout, pipeline }
    }
}

pub struct UnderMirror {
    /// Color times weight, and the weight.
    pub seen: wgpu::TextureView,
    /// Metres from the water to it.
    pub distance: wgpu::TextureView,
    camera: wgpu::Buffer,
    input: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    /// This frame's camera is set and the water shaders read the result.
    ready: bool,
}

impl UnderMirror {
    pub fn new(device: &wgpu::Device, pipeline: &UnderMirrorPipeline, size: (u32, u32), color: &wgpu::TextureView, depth: &wgpu::TextureView) -> Self {
        let target = |label, format| device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size.0.max(1).div_ceil(2), height: size.1.max(1).div_ceil(2), depth_or_array_layers: 1 },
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
            camera, input, pipeline: pipeline.pipeline.clone(), ready: false,
        }
    }

    /// The camera of the pool it is in (`surface_camera`: metres, that pool's plane at y = 0), or None when no
    /// underside is seen or r_underwaterReflections is off.
    pub fn prepare(&mut self, queue: &wgpu::Queue, camera: Option<&SurfaceCamera>) {
        self.ready = camera.is_some();
        if let Some(camera) = camera { queue.write_buffer(&self.camera, 0, bytemuck::bytes_of(camera)); }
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
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.input, &[]);
        pass.draw(0..3, 0..1);
    }
}
