//! Models state.
use crate::renderer::{
    create_entity_prepass_pipeline, create_entity_rain_prepass_pipeline,
    dynamic_model_writes_depth, sampler_entry, scene, Vec3,
    storage_buffer_entry, texture_entry, uniform_entry, upload_texture, Arc,
    DynamicEntityLightingUniform, DynamicGpuTexture, DynamicModelAlphaMode, DynamicModelRenderer,
    DynamicModelVertex, EntityAmbientLightingMode, EntityLegacyFog, EntityWeather, Entry,
    IrradianceVolumeUniform, StaticLightGridGpu, texture_3d_entry,
    depth_array_texture_entry, comparison_sampler_entry,
    Ghoul2BatchMode,
    Ghoul2GpuVertex, Ghoul2PendingDraw, GpuImage, HashMap, PipelineJobManager, TextureData,
    DYNAMIC_MODEL_VERTEX_ATTRIBUTES, GHOUL2_GPU_VERTEX_ATTRIBUTES,
};
use std::hash::Hash;
use std::hash::Hasher;
use wgpu::util::DeviceExt;

/// Everything group 4 binds. Slot 7 is the live celestial cascade array.
///
/// Shadow-caster and depth-only passes (prepass, entity shadows, DLSS motion)
/// use the slim material-only pipeline layouts and never bind group 4, so no
/// pass renders into the cascade array while it is bound: the per-texture
/// "caster" bind group that existed for that reason is gone.
struct LightingInputs<'a> {
    irradiance_view: &'a wgpu::TextureView,
    irradiance_info: &'a wgpu::Buffer,
    volume_sampler: &'a wgpu::Sampler,
    celestial_sampler: &'a wgpu::Sampler,
    celestial_uniform: &'a wgpu::Buffer,
    indirect_probe_view: &'a wgpu::TextureView,
    indirect_probe_info: &'a wgpu::Buffer,
    cloud_view: &'a wgpu::TextureView,
    cloud_sampler: &'a wgpu::Sampler,
    cloud_uniform: &'a wgpu::Buffer,
    tidewater_receiver: &'a crate::renderer::lighting::shadow_resources::TidewaterReceiverBinding,
    water_caustics: &'a crate::renderer::lighting::water_caustics::WaterCausticsBinding,
}

/// Label prefix of the authored fish maps, the only model images `r_picmip` applies to.
const FISH_TEXTURES: &str = "textures/fish/";

impl LightingInputs<'_> {
    fn bind_group(
        &self, device: &wgpu::Device, layout: &wgpu::BindGroupLayout,
        celestial: &wgpu::TextureView, label: &str,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 4,
                    resource: wgpu::BindingResource::TextureView(self.irradiance_view) },
                wgpu::BindGroupEntry { binding: 5,
                    resource: self.irradiance_info.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 6,
                    resource: wgpu::BindingResource::Sampler(self.volume_sampler) },
                wgpu::BindGroupEntry { binding: 7,
                    resource: wgpu::BindingResource::TextureView(celestial) },
                wgpu::BindGroupEntry { binding: 8,
                    resource: wgpu::BindingResource::Sampler(self.celestial_sampler) },
                wgpu::BindGroupEntry { binding: 9,
                    resource: self.celestial_uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 10,
                    resource: wgpu::BindingResource::TextureView(self.indirect_probe_view) },
                wgpu::BindGroupEntry { binding: 11, resource: self.indirect_probe_info.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 12,
                    resource: wgpu::BindingResource::TextureView(self.cloud_view) },
                wgpu::BindGroupEntry { binding: 13,
                    resource: wgpu::BindingResource::Sampler(self.cloud_sampler) },
                wgpu::BindGroupEntry { binding: 14, resource: self.cloud_uniform.as_entire_binding() },
            ].into_iter().chain(self.tidewater_receiver.entries(15, [31, 32])).chain(self.water_caustics.entries(26)).collect::<Vec<_>>(),
        })
    }
}

impl DynamicModelRenderer {
    pub(in crate::renderer) fn new(
        image_cache: Arc<crate::renderer::image_cache::DeviceImages>,
        camera_layout: &wgpu::BindGroupLayout,
        glass_layout: &wgpu::BindGroupLayout,
        surface_format: wgpu::TextureFormat,
        samples: u32,
        white: &GpuImage,
    ) -> Self {
        let device = &image_cache.device;
        let queue = &image_cache.queue;
        // Group 1: the per-texture material. Everything shared and per-frame
        // lives in `lighting_layout` (group 4), so a texture load builds four
        // entries and a lighting change rebuilds two groups, not one per texture.
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA dynamic model texture layout"),
            entries: &[
                texture_entry(0),
                sampler_entry(1),
                uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
                // Source 1 `$bumpmap`. Shared with md3.wgsl and the RT receiver
                // shaders, which simply do not declare it: wgpu only requires a
                // shader's bindings to be a subset of its layout.
                texture_entry(3),
                // `_rmo` of an `r_pbr` MD3 material.
                texture_entry(4),
            ],
        });
        // Group 4: shared model lighting (model_lighting_resources.slang and
        // studio_lighting.wgsl). Binding numbers are the ones the shaders declare.
        let lighting_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA dynamic model lighting layout"),
            entries: &[
                texture_3d_entry(4),
                uniform_entry(5, wgpu::ShaderStages::FRAGMENT),
                sampler_entry(6),
                depth_array_texture_entry(7),
                comparison_sampler_entry(8),
                uniform_entry(9, wgpu::ShaderStages::FRAGMENT),
                texture_3d_entry(10),
                uniform_entry(11, wgpu::ShaderStages::FRAGMENT),
                // Forward cloud shadows (model_lighting_resources.slang).
                texture_entry(12),
                sampler_entry(13),
                uniform_entry(14, wgpu::ShaderStages::FRAGMENT),
            ].into_iter().chain(crate::renderer::lighting::shadow_resources::TidewaterReceiverBinding::layout_entries(15, [31, 32]))
                // Reflected water light (model_lighting_resources.slang).
                .chain(crate::renderer::lighting::water_caustics::WaterCausticsBinding::layout_entries(26, wgpu::ShaderStages::FRAGMENT)).collect::<Vec<_>>(),
        });
        let entity_lighting_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA dynamic model entity lighting uniform"),
            contents: bytemuck::bytes_of(&DynamicEntityLightingUniform::new(
                EntityAmbientLightingMode::default(),
                EntityLegacyFog::default(),
                1.0,
                [0.0; 4],
                EntityWeather::default(),
            )),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        // Slim layouts (material only) serve every pipeline whose shader never
        // reads model lighting: depth prepasses, entity shadows, motion, FX sprites
        // and ropes, glass coverage masks. They need no group 4 at draw time.
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA dynamic model pipeline layout"),
            bind_group_layouts: &[Some(camera_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        // Lit layouts add the shared lighting group at index 4. Groups 2 and 3
        // are holes where the pipeline has no skin or glass group; every draw
        // path binds group 4 once per pass (`lighting_bind_group`).
        let lit_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA dynamic model lit pipeline layout"),
            bind_group_layouts: &[Some(camera_layout), Some(&texture_layout), None, None, Some(&lighting_layout)],
            immediate_size: 0,
        });
        let shader = crate::renderer::slang_source::no_module(device);
        let skin_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA Ghoul2 GPU skinning layout"),
            entries: &[
                storage_buffer_entry(0, true, wgpu::ShaderStages::VERTEX),
                // The per-draw table is also read by the fragment stage, which
                // is where a Source 1 material's phong and the light it reacts
                // to are evaluated per pixel.
                storage_buffer_entry(1, true, wgpu::ShaderStages::VERTEX_FRAGMENT),
            ],
        });
        // DLSS motion prepass only: last frame's bones and transforms. Layouts
        // cost nothing; the pipelines compile on the first DLSS frame.
        let motion_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA DLSS Ghoul2 motion layout"),
            entries: &[
                storage_buffer_entry(super::motion::PREVIOUS_BONES_BINDING, true, wgpu::ShaderStages::VERTEX),
                storage_buffer_entry(super::motion::SKIN_MOTION_BINDING, true, wgpu::ShaderStages::VERTEX),
            ],
        });
        let skin_motion_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA Ghoul2 DLSS motion prepass layout"),
            bind_group_layouts: &[
                Some(camera_layout),
                Some(&texture_layout),
                Some(&skin_layout),
                Some(&motion_layout),
            ],
            immediate_size: 0,
        });
        let skin_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA Ghoul2 GPU skinning pipeline layout"),
            bind_group_layouts: &[
                Some(camera_layout),
                Some(&texture_layout),
                Some(&skin_layout),
            ],
            immediate_size: 0,
        });
        let lit_skin_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA Ghoul2 GPU skinning lit pipeline layout"),
            bind_group_layouts: &[
                Some(camera_layout),
                Some(&texture_layout),
                Some(&skin_layout),
                None,
                Some(&lighting_layout),
            ],
            immediate_size: 0,
        });
        // Glass variants also sample the shared opaque-scene snapshot.
        let glass_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA dynamic model glass pipeline layout"),
            bind_group_layouts: &[Some(camera_layout), Some(&texture_layout), Some(glass_layout), None, Some(&lighting_layout)],
            immediate_size: 0,
        });
        let glass_skin_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA Ghoul2 GPU skinning glass pipeline layout"),
            bind_group_layouts: &[
                Some(camera_layout),
                Some(&texture_layout),
                Some(&skin_layout),
                Some(glass_layout),
                Some(&lighting_layout),
            ],
            immediate_size: 0,
        });
        let skin_shader = crate::renderer::slang_source::no_module(device);
        let repeat_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("JKA dynamic model repeat sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let clamp_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("JKA dynamic model clamp sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let flat_normal = upload_texture(
            device,
            queue,
            &TextureData {
                label: "JKA flat tangent-space normal".to_owned(),
                source: None,
                width: 1,
                height: 1,
                // Tangent space's own +Z once decoded by `tex * 2 - 1`.
                rgba: vec![128, 128, 255, 255].into(),
                rgba16f: None,
                mip_level_count: 1,
                clamp: true,
                // A normal map is data, never colour.
                srgb: false,
            },
        );
        let default_rmo = upload_texture(
            device,
            queue,
            &TextureData {
                label: "JKA default model RMO".to_owned(),
                source: None,
                width: 1,
                height: 1,
                rgba: vec![166, 0, 255, 255].into(),
                rgba16f: None,
                mip_level_count: 1,
                clamp: true,
                srgb: false,
            },
        );
        // The volume is map-owned. Bind a harmless empty atlas when no BSP is
        // loaded, so studio/menu models and all pipeline variants stay valid.
        let irradiance_fallback_texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("JKA model empty irradiance volume"),
                size: wgpu::Extent3d { width: 1, height: 2, depth_or_array_layers: 3 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &[0u8; 24],
        );
        let irradiance_fallback_view =
            irradiance_fallback_texture.create_view(&Default::default());
        let irradiance_fallback_info_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA model empty irradiance volume uniform"),
            contents: bytemuck::bytes_of(&IrradianceVolumeUniform {
                light_from_world: [
                    [1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0],
                ],
                falloff_intensity: [0.0, 0.0, 0.0, 1.0],
                volume_enabled_pad: [0.0; 4],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let irradiance_volume_view = irradiance_fallback_view.clone();
        let irradiance_volume_info_buffer = irradiance_fallback_info_buffer.clone();
        let indirect_probe_view = irradiance_fallback_view.clone();
        let indirect_probe_info = irradiance_fallback_info_buffer.clone();
        let celestial_fallback = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("model celestial shadow fallback"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: crate::renderer::depth_format(), usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let celestial_shadow_view = celestial_fallback.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default()
        });
        let celestial_shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::GreaterEqual), ..Default::default()
        });
        let celestial_shadow_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("model celestial shadow fallback uniform"),
            size: std::mem::size_of::<crate::renderer::ShadowReceiverUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM, mapped_at_creation: false,
        });
        // Zeroed: transform.z == 0 disables the lookup until the renderer
        // installs the shared forward cloud binding.
        let cloud_shadow_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("model cloud shadow fallback uniform"), size: 80,
            usage: wgpu::BufferUsages::UNIFORM, mapped_at_creation: false,
        });
        let tidewater_receiver = crate::renderer::lighting::shadow_resources::TidewaterReceiverBinding::new(device);
        let water_caustics = crate::renderer::lighting::water_caustics::WaterCausticsBinding::new(device);
        let fallback_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA dynamic model white fallback"),
            layout: &texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&white.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&clamp_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: entity_lighting_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&flat_normal.view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&default_rmo.view),
                },
            ],
        });
        let lighting_inputs = LightingInputs {
            irradiance_view: &irradiance_volume_view,
            irradiance_info: &irradiance_volume_info_buffer,
            volume_sampler: &clamp_sampler,
            celestial_sampler: &celestial_shadow_sampler,
            celestial_uniform: &celestial_shadow_uniform,
            indirect_probe_view: &indirect_probe_view,
            indirect_probe_info: &indirect_probe_info,
            cloud_view: &white.view,
            cloud_sampler: &clamp_sampler,
            cloud_uniform: &cloud_shadow_uniform,
            tidewater_receiver: &tidewater_receiver,
            water_caustics: &water_caustics,
        };
        let lighting_bind_group = lighting_inputs.bind_group(
            device, &lighting_layout, &celestial_shadow_view, "JKA dynamic model lighting");
        let vertex_capacity = 4096;
        let index_capacity = 4096;
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA dynamic model vertex buffer"),
            size: vertex_capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA dynamic model index buffer"),
            size: index_capacity,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fx_sprite_instance_capacity = 4096;
        let fx_sprite_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA GPU FX sprite instance buffer"),
            size: fx_sprite_instance_capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let skin_bone_capacity = 4096;
        let skin_draw_capacity = 4096;
        let skin_bone_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA Ghoul2 GPU bone buffer"),
            size: skin_bone_capacity,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let skin_draw_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA Ghoul2 GPU draw buffer"),
            size: skin_draw_capacity,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let skin_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA Ghoul2 GPU skinning bind group"),
            layout: &skin_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: skin_bone_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: skin_draw_buffer.as_entire_binding(),
                },
            ],
        });

        let md3_vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<DynamicModelVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &DYNAMIC_MODEL_VERTEX_ATTRIBUTES,
        };
        let skin_vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Ghoul2GpuVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &GHOUL2_GPU_VERTEX_ATTRIBUTES,
        };
        let [prepass_pipeline, prepass_mask_pipeline, skin_prepass_pipeline, skin_prepass_mask_pipeline, rain_prepass_pipeline, rain_prepass_mask_pipeline, skin_rain_prepass_pipeline, skin_rain_prepass_mask_pipeline] =
            crate::renderer::world::pipelines::build_pipelines("init-model-prepass", [
                &|| create_entity_prepass_pipeline(
                    device,
                    &pipeline_layout,
                    &shader,
                    md3_vertex_layout.clone(),
                    false,
                    crate::renderer::world::pipelines::PrepassMotion::None,
                    "JKA dynamic model depth prepass pipeline",
                ),
                &|| create_entity_prepass_pipeline(
                    device,
                    &pipeline_layout,
                    &shader,
                    md3_vertex_layout.clone(),
                    true,
                    crate::renderer::world::pipelines::PrepassMotion::None,
                    "JKA dynamic model alpha-test depth prepass pipeline",
                ),
                &|| create_entity_prepass_pipeline(
                    device,
                    &skin_pipeline_layout,
                    &skin_shader,
                    skin_vertex_layout.clone(),
                    false,
                    crate::renderer::world::pipelines::PrepassMotion::None,
                    "JKA Ghoul2 GPU skin depth prepass pipeline",
                ),
                &|| create_entity_prepass_pipeline(
                    device,
                    &skin_pipeline_layout,
                    &skin_shader,
                    skin_vertex_layout.clone(),
                    true,
                    crate::renderer::world::pipelines::PrepassMotion::None,
                    "JKA Ghoul2 GPU skin alpha-test depth prepass pipeline",
                ),
                &|| create_entity_rain_prepass_pipeline(
                    device,
                    &pipeline_layout,
                    &shader,
                    md3_vertex_layout.clone(),
                    false,
                    "JKA dynamic model rain lean depth prepass pipeline",
                ),
                &|| create_entity_rain_prepass_pipeline(
                    device,
                    &pipeline_layout,
                    &shader,
                    md3_vertex_layout.clone(),
                    true,
                    "JKA dynamic model alpha-test rain lean depth prepass pipeline",
                ),
                &|| create_entity_rain_prepass_pipeline(
                    device,
                    &skin_pipeline_layout,
                    &skin_shader,
                    skin_vertex_layout.clone(),
                    false,
                    "JKA Ghoul2 GPU skin rain lean depth prepass pipeline",
                ),
                &|| create_entity_rain_prepass_pipeline(
                    device,
                    &skin_pipeline_layout,
                    &skin_shader,
                    skin_vertex_layout.clone(),
                    true,
                    "JKA Ghoul2 GPU skin alpha-test rain lean depth prepass pipeline",
                ),
            ]);

        Self {
            camera_layout: camera_layout.clone(),
            texture_layout,
            entity_lighting_buffer,
            irradiance_volume_view,
            irradiance_volume_info_buffer,
            indirect_probe_view,
            indirect_probe_info,
            _irradiance_fallback_texture: irradiance_fallback_texture,
            irradiance_fallback_view,
            irradiance_fallback_info_buffer,
            fallback_white_view: white.view.clone(),
            celestial_shadow_view,
            lighting_layout,
            lighting_bind_group,
            celestial_shadow_sampler,
            celestial_shadow_uniform,
            cloud_shadow_view: white.view.clone(),
            cloud_shadow_sampler: clamp_sampler.clone(),
            cloud_shadow_uniform,
            tidewater_receiver,
            water_caustics,
            entity_ambient_lighting: EntityAmbientLightingMode::default(),
            entity_sun_relight: None,
            classic_light_linear: false,
            entity_weather_light: None,
            entity_map_grade: None,
            entity_dlights: Vec::new(),
            studio_lights: Vec::new(),
            studio_environment:None,
            entity_dlights_rt_per_pixel: false,
            entity_dlights_fold_start: 0,
            model_brightness: 1.0,
            micro_shadows: 0.0,
            entity_legacy_fog: EntityLegacyFog::default(),
            entity_weather: EntityWeather::default(),
            entity_water: Arc::new(std::collections::HashMap::new()),
            cloud_shadow_sun: [0.0; 4],
            sky_world_live: false,
            sky_world_refreshed: false,
            legacy_fog_compiled: false,
            model_wet_compiled: true,
            pipeline_layout,
            lit_pipeline_layout,
            lit_skin_pipeline_layout,
            glass_pipeline_layout,
            glass_skin_pipeline_layout,
            shader,
            wireframe_pipeline: None,
            stale_pipelines: Default::default(),
            model_pipelines: Default::default(),
            model_vertices: Default::default(),
            skin_vertices: Default::default(),
            skin_source_vertices: Default::default(),
            planar_model_pipelines: Default::default(),
            planar_skin_pipelines: Default::default(),
            planar_skin_source_pipelines: Default::default(),
            camera_portal_model_pipelines: Default::default(),
            camera_portal_skin_pipelines: Default::default(),
            camera_portal_skin_source_pipelines: Default::default(),
            planar_fx_sprite_pipelines: Default::default(),
            planar_fx_rope_pipeline: None,
            planar_model_format: None,
            legacy_blend_mode: 0,
            legacy_vertex_bounds: Default::default(),
            legacy_scene_alias: false,
            legacy_scene_resolve: None,
            legacy_blend: None,
            legacy_blend_passes: None,
            legacy_blend_pipelines: Default::default(),
            studio_capture_pipelines: Default::default(),
            model_glow_pipelines: Default::default(),
            model_alpha_mask: 0,
            fx_sprite_shader: None,
            fx_saber_pipelines: Default::default(),
            fx_rope_shader: None,
            fx_rope_pipeline: None,
            fx_rope_wireframe_pipeline: None,
            fx_sprite_surface_format: surface_format,
            fx_sprite_samples: samples,
            fx_sprite_wireframe_pipeline: None,
            fx_sprite_opaque_pipeline: None,
            fx_sprite_mask_pipeline: None,
            fx_sprite_blend_pipeline: None,
            fx_sprite_mask_blend_pipeline: None,
            fx_sprite_additive_one_pipeline: None,
            fx_sprite_additive_pipeline: None,
            fx_sprite_blend_unlit_pipeline: None,
            fx_sprite_modulate_pipeline: None,
            fx_sprite_dst_color_add_pipeline: None,
            fx_sprite_modulate2x_pipeline: None,
            fx_sprite_darken_pipeline: None,
            fx_sprite_screen_pipeline: None,
            fx_sprite_glow_pipelines: Default::default(),
            fx_zero_alpha_discard: false,
            skin_layout,
            skin_pipeline_layout,
            skin_shader,
            skin_wireframe_pipeline: None,
            skin_pipelines: Default::default(),
            skin_glow_pipelines: Default::default(),
            skin_source_pipelines: Default::default(),
            skin_alpha_mask: 0,
            skin_source_mask: 0,
            prepass_pipeline,
            prepass_mask_pipeline,
            skin_prepass_pipeline,
            skin_prepass_mask_pipeline,
            rain_prepass_pipeline,
            rain_prepass_mask_pipeline,
            skin_rain_prepass_pipeline,
            skin_rain_prepass_mask_pipeline,
            entity_shadow_pipelines: [None, None, None],
            repeat_sampler,
            clamp_sampler,
            flat_normal,
            default_rmo,
            ao_debug: None,
            fallback_bind_group,
            textures: HashMap::new(),
            vertex_buffer,
            index_buffer,
            vertex_capacity,
            index_capacity,
            draws: Vec::new(),
            fx_sprite_instance_buffer,
            fx_sprite_instance_capacity,
            fx_sprite_draws: Vec::new(),
            fx_water_split: std::cell::Cell::new(super::types::FxWaterSplit::Off),
            fx_shapes_mixed: false,
            lightning_gpu: None,
            lightning_gpu_attempted: false,
            resident_fx: None,
            resident_fx_frame: None,
            resident_fx_requested_modes: 0,
            resident_fx_draws: Vec::new(),
            resident_fx_slots: Vec::new(),
            scratch_fx_sprite_instances: Vec::new(),
            blob_mesh_vertices: Vec::new(),
            blob_mesh_indices: Vec::new(),
            ground_marker_mesh_vertices: Vec::new(),
            ground_marker_mesh_indices: Vec::new(),
            ghoul2_meshes: HashMap::new(),
            ghoul2_prepare_serial: 0,
            deform_seconds: 0.0,
            skin_bone_buffer,
            skin_draw_buffer,
            skin_bone_capacity,
            skin_draw_capacity,
            skin_bind_group,
            glass_bind_group: None,
            skin_draws: Vec::new(),
            skin_gore_gpu: None,
            skin_instance_entities: Vec::new(),
            object_motion: false,
            object_blur: false,
            object_motion_advance: true,
            speed_smear: Default::default(),
            static_impostor_frame: None,
            static_impostors: None,
            static_prop_frame: None,
            static_props: Default::default(),
            motion: Default::default(),
            motion_layout,
            skin_motion_pipeline_layout,
            ghoul2_batch_draws: Ghoul2BatchMode::Adaptive,
            model_state_cache: false,
            dynamic_batch_draws: true,
            // Startup applies VideoSettings' serial default through the
            // fallible pool setter.
            model_prepare_threads: 0,
            cpu_pack_pool: None,
            scratch_cpu_pack_jobs: Vec::new(),
            model_render_bundles: false,
            igpu_ab_mode: 0,
            model_bundles: Default::default(),
            perf_bundles: Default::default(),
            md3_geometry_cache: true,
            md3_stream_cache: Default::default(),
            model_index_upload_cache: true,
            index_upload_cache: super::prepare::IndexUploadCache::default(),
            ghoul2_batch_key_cache: true,
            next_texture_binding_id: 1,
            next_ghoul2_group_id: 1,
            capture_prepare: false,
            perf_prepare: super::prepare::PreparePerf::default(),
            perf_phase_calls: std::cell::Cell::new(super::submission::ModelPhaseCalls::default()),
            perf_phase_cpu_ms: std::cell::Cell::new(0.0),
            companion_excluded_entity: None,
            ghoul2_input_instances: 0,
            ghoul2_encoded_draws: 0,
            scratch_vertices: Vec::new(),
            scratch_raw_colors: Vec::new(),
            rt_raw_color_buffer: None,
            scratch_indices: Vec::new(),
            scratch_bones: Vec::new(),
            scratch_draw_data: Vec::new(),
            scratch_bone_offsets: HashMap::new(),
            scratch_skin_pending: Vec::new(),
            scratch_batch_counts: HashMap::new(),
            scratch_group_lookup: HashMap::new(),
            scratch_frame_groups: Vec::new(),
            scratch_group_sort: Vec::new(),
            scratch_group_order: Vec::new(),
            rt_skinning: None,
            cloth_gpu: Default::default(),
            rt_prepared: false,
            frame_texture_keys: HashMap::new(),
            fish_picmip: 0,
            image_cache,
        }
    }

    pub(in crate::renderer) fn set_ghoul2_batch_draws(&mut self, mode: Ghoul2BatchMode) {
        self.ghoul2_batch_draws = mode;
    }

    pub(in crate::renderer) fn set_model_prepare_threads(&mut self, threads: u32) -> Result<(), String> {
        if !matches!(threads, 0 | 1 | 2 | 4) { return Err("expected 0|1|2|4".into()); }
        if threads == self.model_prepare_threads { return Ok(()); }
        let pool = if threads > 1 {
            Some(rayon::ThreadPoolBuilder::new().num_threads(threads as usize)
                .thread_name(|i| format!("jka-model-pack-{i}"))
                .build().map_err(|error| error.to_string())?)
        } else { None };
        self.cpu_pack_pool = pool;
        self.model_prepare_threads = threads;
        Ok(())
    }

    pub(in crate::renderer) fn set_md3_geometry_cache(&mut self, enabled: bool) {
        if self.md3_geometry_cache != enabled {
            self.md3_stream_cache.clear();
            self.index_upload_cache.clear();
            self.md3_geometry_cache = enabled;
        }
    }

    pub(in crate::renderer) fn set_model_index_upload_cache(&mut self, enabled: bool) {
        if self.model_index_upload_cache != enabled {
            self.index_upload_cache.clear();
            self.model_index_upload_cache = enabled;
        }
    }

    pub(in crate::renderer) fn record_cpu_geometry(&mut self,
        source: crate::renderer::ModelGeometrySource, vertices: usize, indices: usize) {
        if self.capture_prepare {
            use crate::renderer::ModelGeometrySource;
            let source = match source {
                ModelGeometrySource::TranslatedFx => ModelGeometrySource::Fx,
                ModelGeometrySource::AnimatedMd3 | ModelGeometrySource::BufferedMd3Additive => ModelGeometrySource::Md3,
                other => other,
            };
            let count = &mut self.perf_prepare.cpu_sources[source as usize];
            count.surfaces += 1;
            count.vertices += vertices as u64;
            count.indices += indices as u64;
        }
    }

    pub(in crate::renderer) fn ghoul2_batch_hash(
        draw: &Ghoul2PendingDraw,
        prepare_authored_glow: bool,
    ) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        draw.alpha_mode.hash(&mut hasher);
        draw.source_material.hash(&mut hasher);
        draw.mesh_key.hash(&mut hasher);
        draw.texture_key.hash(&mut hasher);
        // Glow Off keeps the original batching key and grouping behavior.
        if prepare_authored_glow {
            draw.authored_glow.hash(&mut hasher);
        }
        hasher.finish()
    }

    /// Probe the complete frame in O(n), instead of sampling 64 entries and
    /// missing repeated skins at the tail of a crowd. Only enable the sort
    /// when at least two indexed draws could be eliminated. An individual
    /// two-instance surface is legal to batch, but rarely repays a full sort.
    /// A hash collision can only cause an unnecessary sort: exact keys are
    /// checked again by the grouping pass, and never merged by hash alone.
    pub(in crate::renderer) fn should_adaptively_batch(
        pending: &mut [Ghoul2PendingDraw],
        prepare_authored_glow: bool,
        separate_wireframe_classes: bool,
        excluded_entity: Option<u16>,
        counts: &mut HashMap<(u64, u32), u32>,
    ) -> bool {
        const MIN_SAVED_DRAWS: usize = 2;
        counts.clear();
        let mut saved_draws = 0usize;
        for draw in pending {
            if !matches!(draw.alpha_mode, DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask)
                || Some(draw.entity_num) == excluded_entity
            {
                continue;
            }
            let hash = match draw.batch_hash {
                Some(hash) => hash,
                None => {
                    let hash = Self::ghoul2_batch_hash(draw, prepare_authored_glow);
                    draw.batch_hash = Some(hash);
                    hash
                }
            };
            let wireframe = if separate_wireframe_classes {
                draw.wireframe_class.mask_bit()
            } else { 0 };
            let count = counts.entry((hash, wireframe)).or_insert(0);
            if *count != 0 {
                saved_draws += 1;
                if saved_draws >= MIN_SAVED_DRAWS { return true; }
            }
            *count += 1;
        }
        false
    }

    /// Cached, linear-time gather of visible GLM surfaces. Precomputed unique
    /// group IDs encode invariant mesh/material compatibility; the only work
    /// left on the render thread is bucketing *visible* instances. Sort the
    /// number of distinct groups instead of sorting all surface submissions.
    /// Unlike snapshot-cached visibility this also handles interpolation,
    /// local prediction, LOD, material and companion changes between snaps.
    pub(in crate::renderer) fn prepare_cached_ghoul2_order(
        pending: &[Ghoul2PendingDraw],
        separate_wireframe_classes: bool,
        excluded_entity: Option<u16>,
        mode: Ghoul2BatchMode,
        lookup: &mut HashMap<(u64, u32), usize>,
        groups: &mut Vec<super::prepare::Ghoul2FrameGroup>,
        group_sort: &mut Vec<usize>,
        order: &mut Vec<usize>,
    ) -> bool {
        lookup.clear();
        order.clear();
        group_sort.clear();
        // Reuse the high-water bucket allocation. Clear only buckets actually
        // visited in this frame; old, unused buckets may remain untouched.
        if mode == Ghoul2BatchMode::Off || pending.len() < 2 {
            return false;
        }
        let mut used = 0usize;
        let mut saved = 0usize;
        for (index, draw) in pending.iter().enumerate() {
            if !matches!(draw.alpha_mode, DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask)
                || Some(draw.entity_num) == excluded_entity
            {
                continue;
            }
            let Some(id) = draw.batch_group_id else { continue };
            let wire = if separate_wireframe_classes { draw.wireframe_class.mask_bit() } else { 0 };
            let key = (id, wire);
            let group_index = match lookup.entry(key) {
                Entry::Occupied(entry) => {
                    saved += 1;
                    *entry.get()
                }
                Entry::Vacant(entry) => {
                    let group_index = used;
                    used += 1;
                    if group_index == groups.len() {
                        groups.push(super::prepare::Ghoul2FrameGroup::default());
                    }
                    let group = &mut groups[group_index];
                    group.indices.clear();
                    group.sort_key = (
                        u8::from(matches!(draw.alpha_mode, DynamicModelAlphaMode::Mask)),
                        wire,
                        draw.source_material,
                        draw.texture_binding_id,
                        id,
                    );
                    entry.insert(group_index);
                    group_index
                }
            };
            groups[group_index].indices.push(index);
        }
        if mode == Ghoul2BatchMode::Adaptive && saved < 2 {
            return false;
        }
        group_sort.extend(0..used);
        group_sort.sort_unstable_by_key(|&i| groups[i].sort_key);
        for &i in group_sort.iter() {
            order.extend_from_slice(&groups[i].indices);
        }
        // Preserve order for translucent and companion-excluded surfaces.
        for (index, draw) in pending.iter().enumerate() {
            if !matches!(draw.alpha_mode, DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask)
                || Some(draw.entity_num) == excluded_entity
                || draw.batch_group_id.is_none()
            {
                order.push(index);
            }
        }
        debug_assert_eq!(order.len(), pending.len());
        true
    }

    /// Sort only commutative opaque/masked GLM draws. Transparent and
    /// companion-excluded surfaces retain their relative submission order.
    pub(in crate::renderer) fn sort_ghoul2_pending(
        pending: &mut [Ghoul2PendingDraw],
        prepare_authored_glow: bool,
        separate_wireframe_classes: bool,
        companion_excluded_entity: Option<u16>,
    ) {
        pending.sort_unstable_by(|a, b| {
            let batchable_a = matches!(
                a.alpha_mode,
                DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask
            ) && Some(a.entity_num) != companion_excluded_entity;
            let batchable_b = matches!(
                b.alpha_mode,
                DynamicModelAlphaMode::Opaque | DynamicModelAlphaMode::Mask
            ) && Some(b.entity_num) != companion_excluded_entity;
            match (batchable_a, batchable_b) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                (false, false) => a.sequence.cmp(&b.sequence),
                (true, true) => {
                    let alpha_a = u8::from(matches!(a.alpha_mode, DynamicModelAlphaMode::Mask));
                    let alpha_b = u8::from(matches!(b.alpha_mode, DynamicModelAlphaMode::Mask));
                    let order = alpha_a.cmp(&alpha_b);
                    let order = if separate_wireframe_classes {
                        order.then_with(|| {
                            a.wireframe_class
                                .mask_bit()
                                .cmp(&b.wireframe_class.mask_bit())
                        })
                    } else {
                        order
                    };
                    order
                        // A Source VMT changes the pipeline. Keep it as a
                        // primary sort dimension rather than interleaving
                        // incompatible Source/non-Source draws of a mesh.
                        .then_with(|| a.source_material.cmp(&b.source_material))
                        // Multiple GLM meshes commonly share a skin. Sort
                        // by the existing GPU texture binding instead of
                        // randomizing material locality with a mesh hash.
                        .then_with(|| a.texture_binding_id.cmp(&b.texture_binding_id))
                        .then_with(|| a.texture_key.as_deref().cmp(&b.texture_key.as_deref()))
                        .then_with(|| a.batch_hash.cmp(&b.batch_hash))
                        .then_with(|| a.mesh_key.as_ref().cmp(b.mesh_key.as_ref()))
                        .then_with(|| if prepare_authored_glow {
                            a.authored_glow.cmp(&b.authored_glow)
                        } else { std::cmp::Ordering::Equal })
                }
            }
        });
    }

    pub(in crate::renderer) fn ghoul2_draw_stats(&self) -> (u32, u32) {
        (self.ghoul2_input_instances, self.ghoul2_encoded_draws)
    }

    pub(in crate::renderer) fn set_companion_excluded_entity(&mut self, entity: Option<u16>) {
        self.companion_excluded_entity = entity;
    }

    /// `storage`: GPU cloth writes its surfaces into this buffer from compute.
    /// The usage is only added once that path is in use, and then kept.
    pub(in crate::renderer) fn ensure_vertex_capacity(
        &mut self,
        device: &wgpu::Device,
        required: u64,
        storage: bool,
    ) {
        let has_storage = self.vertex_buffer.usage().contains(wgpu::BufferUsages::STORAGE);
        if required <= self.vertex_capacity && (has_storage || !storage) {
            return;
        }
        self.vertex_capacity = required.next_power_of_two().max(4096).max(self.vertex_capacity);
        let mut usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        if storage || has_storage {
            usage |= wgpu::BufferUsages::STORAGE;
        }
        self.vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA dynamic model vertex buffer"),
            size: self.vertex_capacity,
            usage,
            mapped_at_creation: false,
        });
    }

    pub(in crate::renderer) fn ensure_index_capacity(
        &mut self,
        device: &wgpu::Device,
        required: u64,
    ) {
        if required <= self.index_capacity {
            return;
        }
        self.index_capacity = required.next_power_of_two().max(4096);
        self.index_upload_cache.clear();
        self.index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA dynamic model index buffer"),
            size: self.index_capacity,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
    }

    pub(in crate::renderer) fn set_fx_zero_alpha_discard(&mut self, enabled: bool) {
        if self.fx_zero_alpha_discard == enabled {
            return;
        }
        self.fx_zero_alpha_discard = enabled;
        // Pipelines are lazy; invalidate only source-alpha variants whose
        // fragment entry point actually changes for this A/B. GL_ONE, mask and
        // modulation variants stay hot and are not needlessly recompiled.
        self.fx_sprite_blend_pipeline = None;
        self.fx_sprite_additive_pipeline = None;
        self.fx_sprite_blend_unlit_pipeline = None;
    }

    pub(in crate::renderer) fn ensure_fx_sprite_instance_capacity(
        &mut self,
        device: &wgpu::Device,
        required: u64,
    ) {
        if required <= self.fx_sprite_instance_capacity {
            return;
        }
        self.fx_sprite_instance_capacity = required.next_power_of_two().max(4096);
        self.fx_sprite_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA GPU FX sprite instance buffer"),
            size: self.fx_sprite_instance_capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
    }

    pub(in crate::renderer) fn ensure_skin_capacity(
        &mut self,
        device: &wgpu::Device,
        bone_required: u64,
        draw_required: u64,
    ) {
        let mut changed = false;
        if bone_required > self.skin_bone_capacity {
            self.skin_bone_capacity = bone_required.next_power_of_two().max(4096);
            self.skin_bone_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("JKA Ghoul2 GPU bone buffer"),
                size: self.skin_bone_capacity,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            changed = true;
        }
        if draw_required > self.skin_draw_capacity {
            self.skin_draw_capacity = draw_required.next_power_of_two().max(4096);
            self.skin_draw_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("JKA Ghoul2 GPU draw buffer"),
                size: self.skin_draw_capacity,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            changed = true;
        }
        if changed {
            self.skin_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("JKA Ghoul2 GPU skinning bind group"),
                layout: &self.skin_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.skin_bone_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.skin_draw_buffer.as_entire_binding(),
                    },
                ],
            });
            self.rebuild_rt_skinning_global_bind_group(device);
        }
    }

    /// Cache key for one `TextureData`. Identity is the label plus everything
    /// that changes the GPU resource, because two decodes of the same file must
    /// share a bind group while a repack must not reuse a stale one.
    fn texture_identity(texture: &TextureData) -> String {
        format!(
            "{}|{}x{}|m{}|c{}|s{}|p{}|f{}",
            texture.label,
            texture.width,
            texture.height,
            texture.mip_level_count,
            u8::from(texture.clamp),
            u8::from(texture.srgb),
            texture.rgba.identity(),
            texture.rgba16f.as_ref().map_or(0, |p| p.identity()),
        )
    }

    /// Bind group for one surface's material: its colour map, for Source 1
    /// materials its `$bumpmap`, and for `r_pbr` MD3 materials its `_rmo`.
    ///
    /// All of them are part of the key. A bind group holds every texture view,
    /// so keying on the colour map alone would let two surfaces that share a
    /// base texture but differ in normal map collide and silently take each
    /// other's bind group.
    pub(in crate::renderer) fn ensure_texture(
        &mut self,
        brightness: &mut crate::renderer::brightness::BakedBrightness,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: Option<&Arc<TextureData>>,
        normal_map: Option<&Arc<TextureData>>,
        rmo_map: Option<&Arc<TextureData>>,
    ) -> Option<Arc<str>> {
        let texture = texture?;
        let pointer = |map: Option<&Arc<TextureData>>| map.map_or(0, |map| Arc::as_ptr(map) as usize);
        let pointer_key = [pointer(Some(texture)), pointer(normal_map), pointer(rmo_map)];
        if let Some(key) = self.frame_texture_keys.get(&pointer_key) {
            return Some(Arc::clone(key));
        }

        let mut key = Self::texture_identity(texture);
        for (tag, map) in [("|n:", normal_map), ("|r:", rmo_map)] {
            if let Some(map) = map {
                key.push_str(tag);
                key.push_str(&Self::texture_identity(map));
            }
        }
        let key: Arc<str> = Arc::from(key);
        if let Entry::Vacant(entry) = self.textures.entry(Arc::clone(&key)) {
            let binding_id = self.next_texture_binding_id;
            self.next_texture_binding_id += 1;
            // The fishing fish share the reef fish's `textures/` maps, so they follow `r_picmip` too.
            let picmip = if texture.label.starts_with(FISH_TEXTURES) { self.fish_picmip } else { 0 };
            let image = if brightness.overrides_output() { crate::renderer::textures::upload_texture_picmip(device, queue, texture, picmip) }
                else { crate::renderer::textures::upload_cached_texture_picmip(&self.image_cache, texture, picmip) };
            brightness.register(&image._texture);
            // Deliberately not registered with baked brightness: a normal map is
            // data, not colour, and `register` already skips non-sRGB textures.
            let normal_image = normal_map.map(|normal| crate::renderer::textures::upload_cached_texture_picmip(&self.image_cache, normal, picmip));
            let rmo_image = rmo_map.map(|rmo| crate::renderer::textures::upload_cached_texture_picmip(&self.image_cache, rmo, picmip));
            let sampler = if texture.clamp {
                &self.clamp_sampler
            } else {
                &self.repeat_sampler
            };
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("JKA dynamic model texture {}", texture.label)),
                layout: &self.texture_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&image.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.entity_lighting_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(
                            normal_image
                                .as_ref()
                                .map_or(&self.flat_normal.view, |normal| &normal.view),
                        ),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(
                            &rmo_image.as_ref().unwrap_or(&self.default_rmo).view,
                        ),
                    },
                ],
            });
            entry.insert(DynamicGpuTexture {
                binding_id,
                _image: image,
                _normal_image: normal_image,
                rmo_image,
                bind_group,
            });
        }
        self.frame_texture_keys
            .insert(pointer_key, Arc::clone(&key));
        Some(key)
    }

    /// At map install: drop the fish images made with another `r_picmip`.
    pub(in crate::renderer) fn set_fish_picmip(&mut self, picmip: u32) {
        if self.fish_picmip == picmip { return; }
        self.fish_picmip = picmip;
        self.textures.retain(|key, _| !key.starts_with(FISH_TEXTURES));
        self.frame_texture_keys.clear();
    }

    /// Rebind only on map installation/removal. Reuse model albedo/normal GPU
    /// images; a map change must not reupload every MD3/Ghoul2 material.
    pub(in crate::renderer) fn install_irradiance_volume(
        &mut self,
        device: &wgpu::Device,
        world_grid: Option<&StaticLightGridGpu>,
    ) {
        let (view, info) = if let Some(grid) = world_grid {
            (grid.irradiance_volume_view.clone(), grid.irradiance_volume_uniform_buffer.clone())
        } else {
            (self.irradiance_fallback_view.clone(), self.irradiance_fallback_info_buffer.clone())
        };
        self.irradiance_volume_view = view;
        self.irradiance_volume_info_buffer = info;
        self.indirect_probe_view = self.irradiance_fallback_view.clone();
        self.indirect_probe_info = self.irradiance_fallback_info_buffer.clone();
        self.rebind_model_lighting(device);
    }

    /// The map's light volume, or its graded copy (ponlai_map_grade.rs).
    pub(in crate::renderer) fn set_irradiance_view(&mut self, device: &wgpu::Device, view: wgpu::TextureView) {
        self.irradiance_volume_view = view;
        self.rebind_model_lighting(device);
    }

    /// Reuse the renderer's existing cascades. Texture identity changes only
    /// when shadow resources are recreated; warm frames do not rebind materials.
    pub(in crate::renderer) fn install_celestial_shadows(&mut self, device: &wgpu::Device,
        view: &wgpu::TextureView, sampler: &wgpu::Sampler, uniform: &wgpu::Buffer)
    {
        if &self.celestial_shadow_view == view && &self.celestial_shadow_sampler == sampler
            && &self.celestial_shadow_uniform == uniform { return; }
        self.celestial_shadow_view = view.clone();
        self.celestial_shadow_sampler = sampler.clone();
        self.celestial_shadow_uniform = uniform.clone();
        self.rebind_model_lighting(device);
    }

    /// Share the world receiver's forward cloud shadow map. Rebinds only when
    /// the installed cloud map identity changes.
    pub(in crate::renderer) fn install_cloud_shadows(&mut self, device: &wgpu::Device,
        view: &wgpu::TextureView, sampler: &wgpu::Sampler, uniform: &wgpu::Buffer)
    {
        if &self.cloud_shadow_view == view && &self.cloud_shadow_sampler == sampler
            && &self.cloud_shadow_uniform == uniform { return; }
        self.cloud_shadow_view = view.clone();
        self.cloud_shadow_sampler = sampler.clone();
        self.cloud_shadow_uniform = uniform.clone();
        self.rebind_model_lighting(device);
    }

    /// Share the world receiver's reflected water light. Rebinds only when its
    /// views change (map install / unload), not per frame.
    pub(in crate::renderer) fn install_water_caustics(&mut self, device: &wgpu::Device, binding: &crate::renderer::lighting::water_caustics::WaterCausticsBinding) {
        if self.water_caustics.generation() == binding.generation() { return; }
        self.water_caustics = binding.clone();
        self.rebind_model_lighting(device);
    }

    /// Install additive GI without replacing the authored lightgrid volume.
    pub(in crate::renderer) fn install_indirect_probe_volume(&mut self, device: &wgpu::Device, volume: Option<(&wgpu::TextureView, &wgpu::Buffer)>) {
        let (view, info) = volume.unwrap_or((&self.irradiance_fallback_view, &self.irradiance_fallback_info_buffer));
        if &self.indirect_probe_view == view && &self.indirect_probe_info == info { return; }
        self.indirect_probe_view = view.clone();
        self.indirect_probe_info = info.clone();
        self.rebind_model_lighting(device);
    }

    pub(in crate::renderer) fn install_tidewater_lighting(&mut self, device: &wgpu::Device,
        jobs: &mut PipelineJobManager, source: Option<crate::ocean::TidewaterLighting<'_>>) {
        let before = self.tidewater_receiver.generation().is_some();
        if !self.tidewater_receiver.sync(source) { return; }
        self.rebind_model_lighting(device);
        if before != self.tidewater_receiver.generation().is_some() {
            self.respecialize_pipelines();
            self.prewarm_core_model_pipelines(jobs, device);
        }
    }

    /// Rebuilds the one shared lighting group. Per-texture material groups hold
    /// no lighting resource and are untouched, so a map or lighting change no
    /// longer rebuilds a bind group per texture.
    fn rebind_model_lighting(&mut self, device: &wgpu::Device) {
        let inputs = LightingInputs {
            irradiance_view: &self.irradiance_volume_view,
            irradiance_info: &self.irradiance_volume_info_buffer,
            volume_sampler: &self.clamp_sampler,
            celestial_sampler: &self.celestial_shadow_sampler,
            celestial_uniform: &self.celestial_shadow_uniform,
            indirect_probe_view: &self.indirect_probe_view,
            indirect_probe_info: &self.indirect_probe_info,
            cloud_view: &self.cloud_shadow_view,
            cloud_sampler: &self.cloud_shadow_sampler,
            cloud_uniform: &self.cloud_shadow_uniform,
            tidewater_receiver: &self.tidewater_receiver,
            water_caustics: &self.water_caustics,
        };
        self.lighting_bind_group = inputs.bind_group(
            device, &self.lighting_layout, &self.celestial_shadow_view, "JKA dynamic model lighting (rebound)");
    }

    pub(in crate::renderer) fn set_entity_ambient_lighting(
        &mut self,
        queue: &wgpu::Queue,
        mode: EntityAmbientLightingMode,
    ) {
        self.entity_ambient_lighting = mode;
        self.write_entity_lighting(queue);
    }

    /// Compiles the rain/water wetness path in or out of the model pipelines.
    /// Decided per map (rain, wetness, water surfaces, any entity in water), so
    /// pipelines are respecialized at map load, not while playing.
    pub(in crate::renderer) fn set_model_wet(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        surface_format: wgpu::TextureFormat,
        samples: u32,
        wet: bool,
    ) {
        if wet != self.model_wet_compiled {
            self.model_wet_compiled = wet;
            debug_assert_eq!((surface_format, samples), (self.fx_sprite_surface_format, self.fx_sprite_samples));
            self.respecialize_pipelines();
            self.prewarm_core_model_pipelines(jobs, device);
        }
    }

    /// Applies FogSystem::legacy_self_fog. Called only when fog settings or the
    /// map change; pipelines are respecialized only when fog turns on or off.
    pub(in crate::renderer) fn set_legacy_fog(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
        samples: u32,
        fog: EntityLegacyFog,
        local_fogs: [[f32; 4]; 48],
    ) {
        self.entity_legacy_fog = fog;
        self.write_entity_lighting(queue);
        // Weather and studio lights only refresh the prefix. With local fog
        // off, the mode flag prevents reads of previously uploaded volumes.
        if fog.params[3] > 0.5 {
            queue.write_buffer(
                &self.entity_lighting_buffer,
                super::types::ENTITY_LOCAL_FOG_OFFSET,
                bytemuck::bytes_of(&local_fogs),
            );
        }
        let enabled = fog.params[0] > 0.5 || fog.params[3] > 0.5;
        if enabled != self.legacy_fog_compiled {
            self.legacy_fog_compiled = enabled;
            debug_assert_eq!((surface_format, samples), (self.fx_sprite_surface_format, self.fx_sprite_samples));
            self.respecialize_pipelines();
            self.clear_fx_pipelines();
            self.prewarm_core_model_pipelines(jobs, device);
        }
    }

    pub(in crate::renderer) fn write_entity_lighting(&self, queue: &wgpu::Queue) {
        let mut uniform=DynamicEntityLightingUniform::new(self.entity_ambient_lighting,self.entity_legacy_fog,
            self.model_brightness,self.cloud_shadow_sun,self.entity_weather);
        uniform.values[2]=self.studio_lights.len().min(32) as u32;
        if let Some(env)=self.studio_environment {
            uniform.values[3]=1;
            uniform.studio_ambient=env.ambient;
            uniform.studio_sun=env.sun;
            uniform.studio_sun_direction=env.sun_direction;
        }
        uniform.studio_sun_direction[3]=self.micro_shadows;
        for (i,light) in self.studio_lights.iter().take(32).enumerate() {
            uniform.studio_lights[i*4]=[light.position[0],light.position[1],light.position[2],light.radius];
            uniform.studio_lights[i*4+1]=[light.color[0],light.color[1],light.color[2],light.intensity];
            if let Some(spot)=light.spot {
                uniform.studio_lights[i*4+2]=[spot.direction[0],spot.direction[1],spot.direction[2],spot.inner_cone_cos];
                uniform.studio_lights[i*4+3]=[spot.outer_cone_cos,1.0,0.0,0.0];
            }
        }
        queue.write_buffer(
            &self.entity_lighting_buffer,
            0,
            &bytemuck::bytes_of(&uniform)[..super::types::ENTITY_SKY_WORLD_OFFSET as usize],
        );
    }

    /// Once per frame, before models draw: turns the GPU-written model sky
    /// light off when the previous frame's Blue Water pass stopped refreshing it.
    pub(in crate::renderer) fn retire_sky_world(&mut self, queue: &wgpu::Queue, enabled: bool) {
        let refreshed = std::mem::take(&mut self.sky_world_refreshed);
        if (self.sky_world_live || refreshed) && (!enabled || !refreshed) {
            queue.write_buffer(&self.entity_lighting_buffer, super::types::ENTITY_SKY_WORLD_OFFSET,
                bytemuck::bytes_of(&[[0f32; 4]; 8]));
        }
        self.sky_world_live = enabled && refreshed;
    }

    pub(in crate::renderer) fn set_studio_lights(&mut self, lights:&[crate::renderer::TransientLight],queue:&wgpu::Queue) {
        let lights=&lights[..lights.len().min(32)];
        if self.studio_lights!=lights {self.studio_lights=lights.to_vec();self.write_entity_lighting(queue);}
    }

    pub(in crate::renderer) fn set_studio_environment(&mut self,
        environment:Option<crate::renderer::StudioSceneLighting>,queue:&wgpu::Queue) {
        if self.studio_environment!=environment {
            self.studio_environment=environment;self.write_entity_lighting(queue);
        }
    }

    /// Wet weather on entities (model_weather.wgsl). Called every frame; only
    /// touches the GPU when the sun or the wetness actually changes, so a dry map
    /// costs one struct comparison a frame and no upload.
    pub(in crate::renderer) fn set_entity_weather(
        &mut self,
        queue: &wgpu::Queue,
        weather: EntityWeather,
    ) {
        if weather == self.entity_weather {
            return;
        }
        self.entity_weather = weather;
        self.write_entity_lighting(queue);
    }

    /// `r_snowWeatherLight`: the hue and cover for CPU classic light (EntityLightMemo)
    /// and the relight sky gain in model_lighting.slang. Uploads only on change.
    pub(in crate::renderer) fn set_weather_light(&mut self, queue: &wgpu::Queue, weather_light: Option<super::types::EntityWeatherLight>) {
        if weather_light == self.entity_weather_light {
            return;
        }
        let packed = weather_light.as_ref().map_or([0.0; 4], |o| [o.hue[0], o.hue[1], o.hue[2], 1.0 + o.contribution]);
        self.entity_weather_light = weather_light;
        queue.write_buffer(&self.entity_lighting_buffer, super::types::ENTITY_WEATHER_LIGHT_OFFSET,
            bytemuck::bytes_of(&packed));
    }

    /// Entity prepass input for projected cloud shadows. Called every frame but
    /// only touches the GPU when the direction or the on/off state changes.
    pub(in crate::renderer) fn set_cloud_shadow_sun(&mut self, queue: &wgpu::Queue, sun: [f32; 4]) {
        if sun == self.cloud_shadow_sun {
            return;
        }
        self.cloud_shadow_sun = sun;
        self.write_entity_lighting(queue);
    }

    pub(in crate::renderer) fn set_micro_shadows(&mut self, queue: &wgpu::Queue, strength: f32) {
        if self.micro_shadows != strength {
            self.micro_shadows = strength;
            self.write_entity_lighting(queue);
        }
    }

    pub(in crate::renderer) fn set_model_brightness(
        &mut self,
        queue: &wgpu::Queue,
        brightness: f32,
    ) {
        let brightness = if brightness.is_finite() {
            brightness.max(0.0)
        } else {
            1.0
        };
        if (self.model_brightness - brightness).abs() < f32::EPSILON {
            return;
        }
        self.model_brightness = brightness;
        self.write_entity_lighting(queue);
    }

    /// True when this frame's prepared entities include any depth-writing
    /// geometry, i.e. something the Entity map shadow pass would draw.
    pub(in crate::renderer) fn shadow_skin_sphere(&self, skin:&crate::renderer::Ghoul2GpuSkinning)->Option<(Vec3,f32)> {
        let mesh=self.ghoul2_meshes.get(&skin.mesh_key)?;
        // Frobenius norms bound arbitrary rotations/scales. Convex blend weights
        // cannot exceed the largest individual bone bound.
        let norm=|a:[f32;3],b:[f32;3],c:[f32;3]|(Vec3::from_array(a).length_squared()+Vec3::from_array(b).length_squared()+Vec3::from_array(c).length_squared()).sqrt();
        let mut radius=0.0f32;
        for bone in skin.bones.iter() {
            let linear=norm([bone.row0[0],bone.row0[1],bone.row0[2]],[bone.row1[0],bone.row1[1],bone.row1[2]],[bone.row2[0],bone.row2[1],bone.row2[2]]);
            radius=radius.max(linear*mesh.bind_radius+Vec3::new(bone.row0[3],bone.row1[3],bone.row2[3]).length());
        }
        let jiggle=skin.jiggle_offsets.iter().map(|v|Vec3::new(v[0],v[1],v[2]).length()+v[3].abs()).fold(0.0,f32::max);
        radius=(radius+jiggle+skin.deform.steps.radius())*norm(skin.axis[0],skin.axis[1],skin.axis[2]);
        let origin=Vec3::from_array(scene::render_position(skin.origin));
        (radius.is_finite() && origin.is_finite()).then_some((origin,radius+4.0))
    }

    pub(in crate::renderer) fn has_depth_casters(&self) -> bool {
        self.draws
            .iter()
            .any(|draw| dynamic_model_writes_depth(draw.alpha_mode))
            || self
                .skin_draws
                .iter()
                .any(|draw| dynamic_model_writes_depth(draw.alpha_mode))
    }
}
