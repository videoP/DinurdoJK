//! Reuse the model field cache and evaluation, but batch projected rectangles
//! by base mesh. Render into the opaque scene before refraction captures it.
use super::{rect, valid_matrix, AssetId, Entry, Params, ReefAoCaster, MAX_REEF_CASTERS};
use crate::renderer::screen_slang::{self, ScreenShader};
use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use std::{collections::HashMap, ops::Range};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ReefParams {
    params: Params,
    rect: [f32; 4],
}
const _: () = assert!(std::mem::size_of::<ReefParams>() == 272);

pub(super) struct Batch {
    pipeline: wgpu::RenderPipeline,
    frame_layout: wgpu::BindGroupLayout,
    instances: wgpu::Buffer,
}
impl Batch {
    pub(super) fn new(device: &wgpu::Device, field_layout: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat, samples: u32) -> Self {
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Reef AO projected instances"),
            size: (MAX_REEF_CASTERS * std::mem::size_of::<ReefParams>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Reef AO frame layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false, min_binding_size: std::num::NonZeroU64::new(std::mem::size_of::<ReefParams>() as u64) }, count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2, multisampled: samples > 1 }, count: None,
                },
            ],
        });
        let (decl, load, slang, defines) = if samples > 1 {
            ("@group(0) @binding(1) var depth_tex: texture_depth_multisampled_2d;",
             format!("var d=0.; for(var i=0u;i<{samples}u;i++){{d=max(d,textureLoad(depth_tex,q,i32(i)));}} return d;"),
             ScreenShader::ReefAoMsaa, format!("#define DJK_SAMPLES {samples}u\n"))
        } else {
            ("@group(0) @binding(1) var depth_tex: texture_depth_2d;", "return textureLoad(depth_tex,q,0);".into(),
             ScreenShader::ReefAo, String::new())
        };
        let source = include_str!("reef_batch_generated.wgsl").replace("// DEPTH_DECL", decl).replace("// DEPTH_LOAD", &load);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("Reef AO field batch"), source: wgpu::ShaderSource::Wgsl(source.into()) });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Reef AO pipeline layout"), bind_group_layouts: &[Some(&frame_layout), Some(field_layout)], immediate_size: 0,
        });
        let pipeline = screen_slang::render_defined(device, slang, &defines, &wgpu::RenderPipelineDescriptor {
            label: Some("Reef AO field multiply"), layout: Some(&layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None, multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs_main"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format,
                    blend: Some(wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Dst,
                        dst_factor: wgpu::BlendFactor::Zero, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent::REPLACE }),
                    write_mask: wgpu::ColorWrites::COLOR })] }),
            multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
        });
        Self { pipeline, frame_layout, instances }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(&self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        entries: &HashMap<AssetId, Entry>, casters: &[ReefAoCaster], depth: &wgpu::TextureView,
        color: &wgpu::TextureView, resolve: Option<&wgpu::TextureView>, vp: Mat4, size: (u32,u32)) {
        if size.0 == 0 || size.1 == 0 { return; }
        let inv = vp.inverse();
        if !inv.is_finite() { return; }
        let mut groups: HashMap<AssetId, Vec<ReefParams>> = HashMap::new();
        // Bound total projected fragment work as well as instance count. This
        // prevents a dense near-camera reef from issuing thousands of draws or
        // many full-screen overlapping fields. Candidates are apparent-size sorted.
        let mut remaining = u64::from(size.0) * u64::from(size.1);
        for caster in casters.iter().take(MAX_REEF_CASTERS) {
            if !valid_matrix(caster.matrix) { continue; }
            let id = caster.id();
            let Some(gpu) = entries.get(&id).and_then(|e|e.gpu.as_ref()) else { continue; };
            let f = &gpu.field;
            let Some((x,y,w,h)) = rect(f.min,f.max,vp*caster.matrix,size) else { continue; };
            let pixels = u64::from(w)*u64::from(h);
            if pixels > remaining { continue; }
            remaining -= pixels;
            groups.entry(id).or_default().push(ReefParams {
                params: Params {
                    inverse_view: inv.to_cols_array_2d(),
                    world_to_local: caster.matrix.inverse().to_cols_array_2d(),
                    local_to_world: caster.matrix.to_cols_array_2d(),
                    minimum: f.min.extend(0.).to_array(), extent: (f.max-f.min).extend(0.).to_array(),
                    dims_strength: [f.dims[0] as f32,f.dims[1] as f32,f.dims[2] as f32,0.65*caster.strength],
                    screen: [size.0 as f32,size.1 as f32,0.5,0.],
                },
                rect: [x as f32,y as f32,w as f32,h as f32],
            });
        }
        if groups.is_empty() { return; }
        let mut packed = Vec::new();
        let mut draws: Vec<(AssetId,Range<u32>)> = Vec::with_capacity(groups.len());
        for (id, group) in groups {
            let start = packed.len() as u32;
            packed.extend(group);
            draws.push((id,start..packed.len() as u32));
        }
        queue.write_buffer(&self.instances,0,bytemuck::cast_slice(&packed));
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Reef AO frame binding"), layout: &self.frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.instances.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) }],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Reef AO before water optics"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: color, depth_slice: None, resolve_target: resolve,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0,&binding,&[]);
        for (id, range) in draws {
            if let Some(gpu) = entries.get(&id).and_then(|e|e.gpu.as_ref()) {
                pass.set_bind_group(1,&gpu.binding,&[]);
                pass.draw(0..4,range);
            }
        }
    }
}
