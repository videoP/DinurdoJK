//! `r_aoDebug 3` over models: the AO channel of `ModelPbr::rmo_map`, drawn into the white scene that
//! ao_fields/debug.rs starts (models/ghoul2_ao_debug.slang).
use super::native;
use crate::renderer::{DynamicModelRenderer, Ghoul2GpuVertex, GHOUL2_GPU_VERTEX_ATTRIBUTES};

const SHADER: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/models/ghoul2_ao_debug.slang"));

pub(in crate::renderer) struct ModelAoDebug {
    format: wgpu::TextureFormat,
    depth_samples: u32,
    depth_layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

impl DynamicModelRenderer {
    /// `color` is single-sampled; `depth` is the scene's, with `depth_samples` samples.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn draw_ao_debug(
        &mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, camera: &wgpu::BindGroup,
        depth: &wgpu::TextureView, color: &wgpu::TextureView, format: wgpu::TextureFormat, depth_samples: u32,
    ) {
        if !self.skin_draws.iter().any(|draw| draw.source_material) { return; }
        if self.ao_debug.as_ref().is_none_or(|debug| debug.format != format || debug.depth_samples != depth_samples) {
            self.ao_debug = Some(self.create_ao_debug(device, format, depth_samples));
        }
        let Some(debug) = self.ao_debug.as_ref() else { return };
        let depth = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Model AO debug depth"),
            layout: &debug.depth_layout,
            entries: &[wgpu::BindGroupEntry { binding: 20, resource: wgpu::BindingResource::TextureView(depth) }],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Model AO debug"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&debug.pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(2, &self.skin_bind_group, &[]);
        pass.set_bind_group(3, &depth, &[]);
        pass.set_bind_group(4, &self.lighting_bind_group, &[]);
        for draw in self.skin_draws.iter().filter(|draw| draw.source_material && !draw.portal_only) {
            let Some(texture) = draw.texture_key.as_ref().and_then(|key| self.textures.get(key))
                .filter(|texture| texture.rmo_image.is_some()) else { continue };
            let Some(mesh) = self.ghoul2_meshes.get(&draw.mesh_key) else { continue };
            pass.set_bind_group(1, &texture.bind_group, &[]);
            pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
            pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0,
                draw.first_instance..draw.first_instance.saturating_add(draw.instance_count));
        }
    }

    fn create_ao_debug(&self, device: &wgpu::Device, format: wgpu::TextureFormat, depth_samples: u32) -> ModelAoDebug {
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Model AO debug depth layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 20,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: depth_samples > 1,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Model AO debug pipeline layout"),
            bind_group_layouts: &[Some(&self.camera_layout), Some(&self.texture_layout), Some(&self.skin_layout),
                Some(&depth_layout), Some(&self.lighting_layout)],
            immediate_size: 0,
        });
        let source = if depth_samples > 1 { format!("#define DJK_SAMPLES {depth_samples}u\n{SHADER}") } else { SHADER.to_owned() };
        // The least value stands, as in ao_fields/debug.rs.
        let least = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Min,
        };
        let cache = crate::pipeline_cache::get();
        let pipeline = native::render(device, native::ao_debug(&source), &wgpu::RenderPipelineDescriptor {
            label: Some("Model AO debug pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &self.skin_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("ENABLE_SOURCE_MATERIAL", 1.0)], ..Default::default()
                },
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Ghoul2GpuVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &GHOUL2_GPU_VERTEX_ATTRIBUTES,
                })],
            },
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.skin_shader,
                entry_point: Some("fs_ao_debug"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState { color: least, alpha: wgpu::BlendComponent::REPLACE }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: cache.as_ref(),
        });
        ModelAoDebug { format, depth_samples, depth_layout, pipeline }
    }
}
