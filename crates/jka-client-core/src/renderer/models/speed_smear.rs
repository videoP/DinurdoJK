//! `cg_speedTrail 2`: one extra draw per body surface that stretches its rear
//! side toward where each limb was a moment ago (models/ghoul2_speed.slang).
//!
//! The draws stay out of `skin_draws`, so shadows, prepasses, portals and glow
//! never see them. Only the past pose is added to the shared bone buffer.
use super::native;
use crate::renderer::{
    camera_depth_compare, depth_format, pipeline_hash, scene, Arc, DynamicModelAlphaMode, DynamicModelRenderer,
    DynamicModelSurface, Entry, Ghoul2GpuBone, Ghoul2GpuDrawUniform, Ghoul2GpuVertex, PipelineJobKey,
    PipelineJobManager, GHOUL2_GPU_VERTEX_ATTRIBUTES,
};

struct SmearDraw {
    mesh_key: super::slots::SlotKey,
    texture_key: Option<super::slots::SlotKey>,
    entity_num: u16,
    portal_only: bool,
    instance: u32,
}

#[derive(Default)]
pub(in crate::renderer) struct SpeedSmear {
    draws: Vec<SmearDraw>,
    pipeline: Option<wgpu::RenderPipeline>,
}

impl SpeedSmear {
    pub(super) fn begin_frame(&mut self) { self.draws.clear(); }
    pub(super) fn drop_pipeline(&mut self) { self.pipeline = None; }
}

impl DynamicModelRenderer {
    /// Packs a smear surface. False for every other surface.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record_speed_smear(
        &mut self,
        device: &wgpu::Device,
        surface: &DynamicModelSurface,
        texture_key: Option<&super::slots::SlotKey>,
        classic_light: Option<scene::ClassicEntityLight>,
        bones: &mut Vec<Ghoul2GpuBone>,
        bone_offsets: &mut super::texture_keys::FastMap<usize, u32>,
        draws: &mut Vec<Ghoul2GpuDrawUniform>,
    ) -> bool {
        let Some((skin, past)) = surface.ghoul2_gpu.as_ref()
            .and_then(|skin| skin.speed_smear.as_ref().map(|past| (skin, past))) else { return false };
        if skin.vertices.is_empty() || skin.indices.is_empty() || past.len() != skin.bones.len() {
            return true;
        }
        let mut palette = |pose: &Arc<Vec<Ghoul2GpuBone>>| match bone_offsets.entry(Arc::as_ptr(pose) as usize) {
            Entry::Occupied(entry) => *entry.get(),
            Entry::Vacant(entry) => {
                let base = u32::try_from(bones.len()).unwrap_or(u32::MAX);
                bones.extend_from_slice(pose.as_slice());
                *entry.insert(base)
            }
        };
        let (now, past) = (palette(&skin.bones), palette(past));
        let mut uniform = bytemuck::Zeroable::zeroed();
        super::prepare::pack_ghoul2_uniform(
            &mut uniform, skin, classic_light, now, past, false, None,
            self.entity_water.get(&surface.entity_num), self.deform_seconds,
        );
        uniform.axis1[3] = f32::from(u8::from(surface.alpha_mode == DynamicModelAlphaMode::MaskBlend));
        let serial = self.ghoul2_prepare_serial;
        let (mesh_key, mesh) = super::draw::ghoul2_mesh(&mut self.ghoul2_meshes, device, skin);
        mesh.last_used = serial;
        self.speed_smear.draws.push(SmearDraw {
            mesh_key,
            texture_key: texture_key.cloned(),
            entity_num: surface.entity_num,
            portal_only: surface.portal_only,
            instance: u32::try_from(draws.len()).unwrap_or(u32::MAX),
        });
        draws.push(uniform);
        true
    }

    /// Compiled on a worker the first time somebody smears.
    pub(super) fn ensure_speed_smear_pipeline(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device) {
        if self.speed_smear.draws.is_empty() || self.speed_smear.pipeline.is_some() { return; }
        let (format, samples) = (self.fx_sprite_surface_format, self.fx_sprite_samples);
        let (fog, wet) = (self.legacy_fog_compiled, self.model_wet_compiled);
        let key = PipelineJobKey::new("speed-smear", 0, pipeline_hash(&(format, samples, fog, wet)));
        if let Some(pipeline) = jobs.take_ready(key) {
            self.speed_smear.pipeline = Some(pipeline);
            return;
        }
        let (device, layout, shader) = (device.clone(), self.lit_skin_pipeline_layout.clone(), self.skin_shader.clone());
        jobs.request(key, "Force Speed smear", move || create_pipeline(&device, &layout, &shader, format, samples, fog, wet));
    }

    pub(super) fn draw_speed_smear<'a>(
        &'a self, pass: &mut wgpu::RenderPass<'a>, camera: &'a wgpu::BindGroup, excluded_entity: Option<u16>,
    ) {
        let Some(pipeline) = self.speed_smear.pipeline.as_ref() else { return };
        let mut bound = false;
        for draw in self.speed_smear.draws.iter()
            .filter(|draw| !draw.portal_only && Some(draw.entity_num) != excluded_entity)
        {
            let Some(mesh) = self.ghoul2_meshes.get(&draw.mesh_key) else { continue };
            if !bound {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, camera, &[]);
                pass.set_bind_group(2, &self.skin_bind_group, &[]);
                pass.set_bind_group(4, &self.lighting_bind_group, &[]);
                bound = true;
            }
            let texture = draw.texture_key.as_ref()
                .and_then(|key| self.textures.get(key))
                .map_or(&self.fallback_bind_group, |texture| &texture.bind_group);
            pass.set_bind_group(1, texture, &[]);
            pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
            pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0, draw.instance..draw.instance + 1);
        }
    }
}

fn create_pipeline(
    device: &wgpu::Device, layout: &wgpu::PipelineLayout, shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat, samples: u32, fog: bool, wet: bool,
) -> wgpu::RenderPipeline {
    let cache = crate::pipeline_cache::get();
    native::render(device, native::speed(false), &wgpu::RenderPipelineDescriptor {
        label: Some("JKA Force Speed smear pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_speed_smear"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Ghoul2GpuVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &GHOUL2_GPU_VERTEX_ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(false),
            depth_compare: Some(camera_depth_compare()),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_speed_smear"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[
                    ("ENABLE_LEGACY_FOG", f64::from(u8::from(fog))),
                    ("ENABLE_MODEL_WET", f64::from(u8::from(wet))),
                ],
                ..Default::default()
            },
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: cache.as_ref(),
    })
}
