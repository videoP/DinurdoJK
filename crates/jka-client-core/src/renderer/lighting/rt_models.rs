//! Local RT light receivers for the existing transient model geometry stream.
use super::*;
use crate::renderer::models::native::{Recipe, VertexStage};
use crate::renderer::models::pipelines::create_dynamic_model_pipeline_recipe_tracked;
use crate::renderer::screen_slang;

struct CompiledRtModelReceivers {
    key: (wgpu::TextureFormat, u32, bool, bool),
    lights_layout: wgpu::BindGroupLayout,
    vertex: VertexStage,
    opaque: wgpu::RenderPipeline,
    mask: wgpu::RenderPipeline,
    blend: wgpu::RenderPipeline,
    mask_blend: wgpu::RenderPipeline,
}

pub(super) struct RtModelReceivers {
    pub key: (wgpu::TextureFormat, u32, bool, bool),
    pub lights_layout: wgpu::BindGroupLayout,
    pub lights: wgpu::BindGroup,
    /// The accepted vertex stage of the opaque pipeline, reused by the capsule mask.
    pub vertex: VertexStage,
    pub opaque: wgpu::RenderPipeline,
    pub mask: wgpu::RenderPipeline,
    pub blend: wgpu::RenderPipeline,
    pub mask_blend: wgpu::RenderPipeline,
}

impl Renderer {
    pub(super) fn ensure_rt_model_receivers(&mut self) {
        if self.dynamic_lights_mode != DynamicLightsMode::RayTracedHardware
            || !self.hardware_rt_active()
        {
            return;
        }
        let key = (
            self.scene_format(),
            self.msaa_samples,
            self.dynamic_model_renderer.legacy_fog_compiled,
            self.map_light_simulation_active(),
        );
        if let Some(rt) = self.ray_traced_shadows.as_mut() {
            discard_incompatible_receivers(&mut rt.model_receivers, key);
            if rt.model_receivers.is_some() {
                return;
            }
        }
        let Some(rt) = self.ray_traced_shadows.as_ref() else {
            return;
        };
        if self.world.is_none() {
            return;
        }

        let job_key = PipelineJobKey::new("rt-model-receivers", 0, pipeline_hash(&key));
        if let Some(compiled) = self
            .pipeline_jobs
            .take_ready::<CompiledRtModelReceivers>(job_key)
        {
            // Bind groups carry map-owned light buffers, so build this cheap piece
            // on the render thread at install time. A worker result can therefore
            // survive a map transition without retaining or rebinding stale buffers.
            let Some(world) = self.world.as_ref() else {
                return;
            };
            let lights = model_lights_bind_group(
                &self.device, &compiled.lights_layout, world, &self.lighting_settings_buffer,
            );
            if let Some(rt) = self.ray_traced_shadows.as_mut() {
                rt.model_receivers = Some(RtModelReceivers {
                    key: compiled.key,
                    lights_layout: compiled.lights_layout,
                    lights,
                    vertex: compiled.vertex,
                    opaque: compiled.opaque,
                    mask: compiled.mask,
                    blend: compiled.blend,
                    mask_blend: compiled.mask_blend,
                });
            }
            return;
        }

        let device = self.device.clone();
        let camera_layout = self.camera_layout.clone();
        let texture_layout = self.dynamic_model_renderer.texture_layout.clone();
        let model_lighting_layout = self.dynamic_model_renderer.lighting_layout.clone();
        let receiver_layout = rt.receiver_layout.clone();
        self.pipeline_jobs
            .request(job_key, "RT dynamic-model receiver pipelines", move || {
                let lights_layout = light_layout(&device);
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("RT model receiver layout"),
                    bind_group_layouts: &[
                        Some(&camera_layout),
                        Some(&texture_layout),
                        Some(&lights_layout),
                        Some(&receiver_layout),
                        Some(&model_lighting_layout),
                    ],
                    immediate_size: 0,
                });
                let shader = crate::renderer::slang_source::no_module(&device);
                let source = screen_slang::rt_model_source(key.3);
                let pipeline = |alpha| create_dynamic_model_pipeline_recipe_tracked(
                    &device, &layout, &shader, key.0, key.1, alpha, key.2, true, true,
                    Recipe { tidewater: false, vertex: &source, fragment: &source, groups: screen_slang::RT_MODEL_GROUPS },
                );
                let opaque = pipeline(DynamicModelAlphaMode::Opaque);
                CompiledRtModelReceivers {
                    key,
                    lights_layout,
                    vertex: opaque.vertex,
                    opaque: opaque.pipeline,
                    mask: pipeline(DynamicModelAlphaMode::Mask).pipeline,
                    blend: pipeline(DynamicModelAlphaMode::Blend).pipeline,
                    mask_blend: pipeline(DynamicModelAlphaMode::MaskBlend).pipeline,
                }
            });
    }
}

/// Map-owned light buffers and the local-light shadow cache. Rebuilt on
/// install and when a Studio scene parks or restores that cache.
pub(super) fn model_lights_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    world: &crate::renderer::WorldGpu,
    lighting_settings_buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("RT model local lights"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: world.light_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: world._cluster_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: lighting_settings_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&world.local_shadows.cube_view),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::Sampler(&world.local_shadows.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 17,
                resource: world.local_shadows.glass_buffer.as_entire_binding(),
            },
        ],
    })
}

fn discard_incompatible_receivers(
    receivers: &mut Option<RtModelReceivers>,
    key: (wgpu::TextureFormat, u32, bool, bool),
) {
    // A worker may take several frames. Old pipelines cannot bridge a change
    // in attachment format/MSAA; normal model lighting is the safe fallback.
    if receivers.as_ref().is_some_and(|models| models.key != key) {
        *receivers = None;
    }
}

fn light_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let mut entries = std::array::from_fn::<_, 3, _>(|binding| wgpu::BindGroupLayoutEntry {
        binding: binding as u32,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: if binding == 2 {
                wgpu::BufferBindingType::Uniform
            } else {
                wgpu::BufferBindingType::Storage { read_only: true }
            },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }).to_vec();
    entries.extend([
        wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::CubeArray,
                multisampled: false,
            },
            count: None,
        },
        comparison_sampler_entry(5),
        wgpu::BindGroupLayoutEntry {
            binding: 17,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
    ]);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("RT model local lights"),
        entries: &entries,
    })
}

// rt_models_generated.slang adds one vertex attribute to DynamicModelVertex's own; it must land past all of
// them, on the location the pipeline's second vertex buffer binds.
const _: () = assert!(
    RT_RECEIVER_RAW_COLOR_LOCATION == 7,
    "update raw_color in rt_models_generated.slang"
);

