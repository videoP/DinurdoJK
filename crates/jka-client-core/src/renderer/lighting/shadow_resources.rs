//! Lighting shadow resources.
use crate::renderer::{
    bevy_cascade_bounds, create_shadow_receiver_bind_group, weather, GpuVertex, Mat4,
    ShadowCasterUniform, ShadowReceiverUniform, Vec3, WeatherSurfaceUniform,
    BEVY_CSM_OVERLAP_PROPORTION, BEVY_CSM_SHADOW_DEPTH_BIAS, BEVY_CSM_SHADOW_NORMAL_BIAS,
    depth_format, FALLBACK_SUN_DIRECTION, SHADOW_CASCADES, SHADOW_MAP_SIZE, VERTEX_ATTRIBUTES,
    SunVisibilityMode, DynamicShadowsMode, Camera,
};
use wgpu::util::DeviceExt;

#[derive(Clone, Copy)]
pub(in crate::renderer) struct OriginalSunShadowCache {
    pub(in crate::renderer) map_identity: u64,
    pub(in crate::renderer) direction: [f32; 3],
    pub(in crate::renderer) view_proj: Mat4,
    pub(in crate::renderer) texel_size: f32,
}

/// Static sun shadows are captured in light space and reused as long as the
/// camera frustum still fits inside their padded projection. This is a GPU
/// depth cache, not a baked lightmap, and never contains moving entity casters.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct CachedStaticCascade {
    pub(in crate::renderer) matrix: Mat4,
    pub(in crate::renderer) texel_size: f32,
    pub(in crate::renderer) map_id: u64,
    pub(in crate::renderer) sun_direction: [f32; 3],
    pub(in crate::renderer) visibility: SunVisibilityMode,
    pub(in crate::renderer) draw_inline_models: bool,
    pub(in crate::renderer) draw_bsp_model_surfaces: bool,
    pub(in crate::renderer) tinted_glass: bool,
    pub(in crate::renderer) generation: u64,
}

/// Expand the initial light-space footprint so modest camera motion can reuse
/// the same depth texture. Moving nearer an edge forces a fresh capture.
pub(in crate::renderer) fn padded_static_shadow_matrix(matrix: Mat4) -> Mat4 {
    Mat4::from_cols(
        crate::renderer::Vec4::new(0.80, 0.0, 0.0, 0.0),
        crate::renderer::Vec4::new(0.0, 0.80, 0.0, 0.0),
        crate::renderer::Vec4::new(0.0, 0.0, 0.80, 0.0),
        crate::renderer::Vec4::new(0.0, 0.0, 0.10, 1.0),
    ) * matrix
}

pub(in crate::renderer) fn static_shadow_covers_camera(
    cached: Mat4, camera: &Camera, width: u32, height: u32, cascade: usize,
) -> bool {
    // A margin remains between the new frustum and the cached depth border.
    // The z check matters: a moving camera can otherwise reuse a projection
    // which clips a blocker even though its XY coordinates still fit.
    let bounds = bevy_cascade_bounds();
    let near = if cascade == 0 { crate::renderer::BEVY_CSM_MINIMUM_DISTANCE }
        else { (1.0 - BEVY_CSM_OVERLAP_PROPORTION) * bounds[cascade - 1] };
    camera.frustum_corners(width, height, near, bounds[cascade]).iter().all(|&p| {
        let q = cached.transform_point3(p);
        q.is_finite() && q.x.abs() < 0.87 && q.y.abs() < 0.87
            && q.z > 0.065 && q.z < 0.935
    })
}

pub(in crate::renderer) struct StaticSkySnapshot {
    pub(in crate::renderer) sky_depth: wgpu::Texture,
    pub(in crate::renderer) sky_layer_views: Vec<wgpu::TextureView>,
}

impl StaticSkySnapshot {
    fn new(device: &wgpu::Device, size: u32) -> Self {
    // Keep static sky admission separate from moving sky surfaces. Ordinary
    // static caster depth lives directly in the receiver array; it is never
    // copied each frame or overwritten by the moving-caster layers.
    let static_sky_depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA static CSM cached sky admission"),
        size: wgpu::Extent3d { width: size, height: size,
            depth_or_array_layers: SHADOW_CASCADES as u32 },
        mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
        format: depth_format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let static_sky_layer_views = (0..SHADOW_CASCADES).map(|index| {
        static_sky_depth.create_view(&wgpu::TextureViewDescriptor {
            label: Some("JKA static CSM cached sky layer"),
            format: Some(depth_format()), dimension: Some(wgpu::TextureViewDimension::D2),
            base_mip_level: 0, mip_level_count: Some(1),
            base_array_layer: index as u32, array_layer_count: Some(1),
            aspect: wgpu::TextureAspect::DepthOnly,
            usage: Some(wgpu::TextureUsages::RENDER_ATTACHMENT),
        })
    }).collect::<Vec<_>>();

        Self { sky_depth: static_sky_depth, sky_layer_views: static_sky_layer_views }
    }
}

pub(in crate::renderer) struct ShadowResources {
    pub(in crate::renderer) _texture: wgpu::Texture,
    /// Full CSM array edge (`r_shadowMapSize`); the texture is 1x1 while parked.
    pub(in crate::renderer) size: u32,
    pub(in crate::renderer) _array_view: wgpu::TextureView,
    pub(in crate::renderer) layer_views: Vec<wgpu::TextureView>,
    /// Static sky admission, restored only when moving sky surfaces affect it.
    pub(in crate::renderer) sky_snapshot: Option<StaticSkySnapshot>,
    pub(in crate::renderer) static_cascades: [Option<CachedStaticCascade>; SHADOW_CASCADES],
    pub(in crate::renderer) rendered_generations: [u64; SHADOW_CASCADES],
    pub(in crate::renderer) next_generation: u64,
    pub(in crate::renderer) last_csm_mode: Option<DynamicShadowsMode>,
    pub(in crate::renderer) dynamic_sky_layers: u32,
    pub(in crate::renderer) live_layers_initialized: u32,
    pub(in crate::renderer) live_layers_occupied: u32,
    pub(in crate::renderer) live_bsp_casters: [Option<super::shadow_coverage::LiveBspCasters>; SHADOW_CASCADES],
    /// What each live layer holds, while that is only BSP casters at rest.
    pub(in crate::renderer) live_layer_contents: [Option<(super::shadow_coverage::LiveLayerView, u64)>; SHADOW_CASCADES],
    /// One-second diagnostic counters, enabled with JKA_CSM_CACHE_DEBUG=1.
    pub(in crate::renderer) cache_debug_epoch: std::time::Instant,
    pub(in crate::renderer) cache_debug_frames: u32,
    pub(in crate::renderer) cache_debug_captures: u32,
    pub(in crate::renderer) cache_debug_sky_copies: u32,
    pub(in crate::renderer) cache_debug_live_passes: u32,
    /// Last array slice: original BSP sun, never sampled by runtime CSM.
    pub(in crate::renderer) original_sun_cache: Option<OriginalSunShadowCache>,
    pub(in crate::renderer) _sky_texture: wgpu::Texture,
    pub(in crate::renderer) sky_array_view: wgpu::TextureView,
    pub(in crate::renderer) sky_layer_views: Vec<wgpu::TextureView>,
    pub(in crate::renderer) legacy_sampler: wgpu::Sampler,
    pub(in crate::renderer) bevy_sampler: wgpu::Sampler,
    // Static weather exposure uses the same R32F roof-height field as rain
    // collision. A dedicated non-filtering sampler lets shaders gather the four
    // neighboring heights in one instruction for a smooth shelter boundary.
    pub(in crate::renderer) _weather_fallback_texture: wgpu::Texture,
    pub(in crate::renderer) weather_height_view: wgpu::TextureView,
    pub(in crate::renderer) rain_surface: wgpu::TextureView,
    pub(in crate::renderer) weather_sampler: wgpu::Sampler,
    /// Weather snow melt mask (group 3 binding 37), or its 1x1 fallback.
    pub(in crate::renderer) snow_melt_view: wgpu::TextureView,
    pub(in crate::renderer) snow_melt_fallback: wgpu::TextureView,
    /// One immutable 256² tile with mips per device, allocated on first tiled rain.
    pub(in crate::renderer) rain_beads: Option<wgpu::TextureView>,
    pub(in crate::renderer) receiver_buffer: wgpu::Buffer,
    pub(in crate::renderer) weather_surface_buffer: wgpu::Buffer,
    pub(in crate::renderer) receiver_bind_group: wgpu::BindGroup,
    /// Forward cloud shadows (group 3 bindings 18..=20), shared with models.
    pub(in crate::renderer) forward_cloud: ForwardCloudBinding,
    pub(in crate::renderer) tidewater_receiver: TidewaterReceiverBinding,
    /// Reflected water light (group 3 bindings 32..=35), shared with models.
    pub(in crate::renderer) water_caustics: super::water_caustics::WaterCausticsBinding,
    /// Promoted ocean seabed (group 3 bindings 42..=44).
    pub(in crate::renderer) seabed: super::seabed::SeabedBinding,
    pub(in crate::renderer) caster_buffers: Vec<wgpu::Buffer>,
    pub(in crate::renderer) caster_bind_groups: Vec<wgpu::BindGroup>,
    pub(in crate::renderer) pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) mask_pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) bevy_pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) bevy_mask_pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) bevy_translucent_pipeline: wgpu::RenderPipeline,
    pub(in crate::renderer) bevy_sky_pipeline: wgpu::RenderPipeline,
}

/// The cloud shadow map that world and model shaders sample directly, so the
/// screen-space Blue Water cloud pass (and its depth prepass) is not needed.
/// `view`/`sampler` are the installed cloud map or the 1x1 fallback; the
/// uniform's `transform.z` gates the lookup in the shaders.
pub(in crate::renderer) struct ForwardCloudBinding {
    pub(in crate::renderer) _fallback_texture: wgpu::Texture,
    pub(in crate::renderer) fallback_view: wgpu::TextureView,
    pub(in crate::renderer) fallback_sampler: wgpu::Sampler,
    pub(in crate::renderer) uniform: wgpu::Buffer,
    pub(in crate::renderer) view: wgpu::TextureView,
    pub(in crate::renderer) sampler: wgpu::Sampler,
    /// Whether the uniform currently enables the lookup.
    pub(in crate::renderer) active: bool,
}

/// Bytes of the shader-side ForwardCloudShadow: the Blue Water CloudShadow
/// uniform (64 B) followed by the render-to-cloud-space transform.
pub(in crate::renderer) const FORWARD_CLOUD_UNIFORM_SIZE: u64 = 80;
pub(in crate::renderer) const FORWARD_CLOUD_SOURCE_SIZE: u64 = 64;

/// Always present in the receiver layouts. The views/buffer are replaced only
/// when WP10's resource generation or availability changes.
#[derive(Clone)]
pub(in crate::renderer) struct TidewaterReceiverBinding {
    fallback_view: wgpu::TextureView,
    fallback_params: wgpu::Buffer,
    views: [wgpu::TextureView; 7],
    fish_shadow: wgpu::TextureView,
    coral_shadow: wgpu::TextureView,
    params: wgpu::Buffer,
    samplers: [wgpu::Sampler; 3],
    generation: Option<u64>,
}
impl TidewaterReceiverBinding {
    pub(in crate::renderer) fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Tidewater receiver fallback"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float, usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let fallback_view = texture.create_view(&Default::default());
        let fallback_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Tidewater receiver zero params"),
            size: std::mem::size_of::<crate::ocean::TidewaterHookParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM, mapped_at_creation: false,
        });
        let sampler = |address, aniso| device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: address, address_mode_v: address,
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: aniso,
            ..Default::default()
        });
        Self { views: std::array::from_fn(|_| fallback_view.clone()), fish_shadow: fallback_view.clone(), coral_shadow: fallback_view.clone(), params: fallback_params.clone(),
            fallback_view, fallback_params, generation: None, samplers: [
                sampler(wgpu::AddressMode::Repeat, 1), sampler(wgpu::AddressMode::ClampToEdge, 1),
                sampler(wgpu::AddressMode::Repeat, 8),
            ] }
    }
    pub(in crate::renderer) fn sync(&mut self, source: Option<crate::ocean::TidewaterLighting<'_>>) -> bool {
        let generation = source.as_ref().map(|s| s.generation());
        if self.generation == generation { return false; }
        self.generation = generation;
        if let Some(s) = source {
            self.views = [s.waves0, s.level0, s.waves1, s.level1, s.sea_detail_noise, s.caustics_fine, s.caustics_broad].map(|v| (*v).clone());
            self.fish_shadow = s.fish_shadow.clone();
            self.coral_shadow = s.coral_shadow.unwrap_or(&self.fallback_view).clone();
            self.params = s.hook_params.clone();
        } else {
            self.views = std::array::from_fn(|_| self.fallback_view.clone());
            self.fish_shadow = self.fallback_view.clone();
            self.coral_shadow = self.fallback_view.clone();
            self.params = self.fallback_params.clone();
        }
        true
    }
    pub(in crate::renderer) fn generation(&self) -> Option<u64> { self.generation }
    /// Eleven slots from `base`, and the fish and coral shadow maps' own.
    pub(in crate::renderer) fn layout_entries(base: u32, shadow_maps: [u32; 2]) -> Vec<wgpu::BindGroupLayoutEntry> {
        use crate::renderer::{texture_entry, uniform_entry, sampler_entry};
        (base..base+7).map(texture_entry)
            .chain([uniform_entry(base+7, wgpu::ShaderStages::FRAGMENT)])
            .chain((base+8..base+11).map(sampler_entry)).chain(shadow_maps.map(texture_entry)).collect()
    }
    pub(in crate::renderer) fn entries(&self, base: u32, shadow_maps: [u32; 2]) -> Vec<wgpu::BindGroupEntry<'_>> {
        self.views.iter().enumerate().map(|(i, v)| wgpu::BindGroupEntry {
            binding: base + i as u32, resource: wgpu::BindingResource::TextureView(v),
        }).chain([wgpu::BindGroupEntry { binding: base+7, resource: self.params.as_entire_binding() }])
        .chain(self.samplers.iter().enumerate().map(|(i, s)| wgpu::BindGroupEntry {
            binding: base+8+i as u32, resource: wgpu::BindingResource::Sampler(s),
        })).chain(shadow_maps.into_iter().zip([&self.fish_shadow, &self.coral_shadow]).map(|(binding, view)| wgpu::BindGroupEntry {
            binding, resource: wgpu::BindingResource::TextureView(view),
        })).collect()
    }
}

impl ForwardCloudBinding {
    pub(in crate::renderer) fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("forward cloud shadow fallback"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let fallback_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let fallback_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("forward cloud shadow sampler"),
            address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        // Zero-initialized: transform.z == 0 keeps every lookup disabled.
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("forward cloud shadow uniform"),
            size: FORWARD_CLOUD_UNIFORM_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            view: fallback_view.clone(), sampler: fallback_sampler.clone(),
            _fallback_texture: texture, fallback_view, fallback_sampler, uniform, active: false,
        }
    }
}

impl ShadowResources {
    pub(in crate::renderer) fn parked(&self) -> bool {
        self._texture.width() == 1
    }

    /// `r_shadowMapSize`. Returns true when the arrays were recreated (same
    /// rebind duty as `set_parked`); a parked array takes the size on unpark.
    pub(in crate::renderer) fn set_size(&mut self, device: &wgpu::Device, size: u32) -> bool {
        if self.size == size {
            return false;
        }
        self.size = size;
        if self.parked() {
            return false;
        }
        self.recreate_arrays(device, size);
        true
    }

    /// Swap between full-size and 1x1 arrays. Returns true when the views
    /// changed, so the caller must rebuild every bind group that samples them.
    /// All cached depth is invalidated; the next drawn frame recaptures it.
    pub(in crate::renderer) fn set_parked(&mut self, device: &wgpu::Device, parked: bool) -> bool {
        if self.parked() == parked {
            return false;
        }
        self.recreate_arrays(device, if parked { 1 } else { self.size });
        true
    }

    fn recreate_arrays(&mut self, device: &wgpu::Device, size: u32) {
        let (texture, array_view, layer_views, sky_texture, sky_array_view, sky_layer_views) =
            create_shadow_arrays(device, size);
        self._texture = texture;
        self._array_view = array_view;
        self.layer_views = layer_views;
        self._sky_texture = sky_texture;
        self.sky_array_view = sky_array_view;
        self.sky_layer_views = sky_layer_views;
        self.sky_snapshot = None;
        self.static_cascades = [None; SHADOW_CASCADES];
        self.rendered_generations = [0; SHADOW_CASCADES];
        self.last_csm_mode = None;
        self.dynamic_sky_layers = 0;
        self.live_layers_initialized = 0;
        self.live_layers_occupied = 0;
        self.forget_live_layers();
        self.original_sun_cache = None;
    }

    /// The live layers may hold another world's casters, or none: draw them again.
    pub(in crate::renderer) fn forget_live_layers(&mut self) {
        self.live_bsp_casters = [None; SHADOW_CASCADES];
        self.live_layer_contents = [None; SHADOW_CASCADES];
    }

    pub(in crate::renderer) fn ensure_sky_snapshot(&mut self, device: &wgpu::Device) {
        if self.sky_snapshot.is_none() {
            self.sky_snapshot = Some(StaticSkySnapshot::new(device, self.size));
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(in crate::renderer) struct LocalShadowCacheEntry {
    pub(in crate::renderer) light_index: Option<usize>,
    pub(in crate::renderer) last_used: u64,
}

pub(in crate::renderer) struct LocalShadowResources {
    pub moving_face_masks: Vec<u32>,
    /// Conservative 8 octants containing moving casters (bit 0 = -x,-y,-z).
    pub moving_octant_masks: Vec<u32>,
    pub ab_last_cpu_ms: f64,
    pub ab_last_dynamic_faces: u32,
    pub ab_last_entity_face_pairs: u32,
    pub ab_last_bsp_face_pairs: u32,
    pub ab_last_static_rebuilds: u32,
    pub moving_cameras: Option<crate::renderer::lighting::entity_shadows::EntityShadowState>,
    pub(in crate::renderer) _texture: wgpu::Texture,
    pub(in crate::renderer) cube_view: wgpu::TextureView,
    pub(in crate::renderer) sampler: wgpu::Sampler,
    pub(in crate::renderer) layer_views: Vec<wgpu::TextureView>,
    pub(in crate::renderer) caster_buffers: Vec<wgpu::Buffer>,
    pub(in crate::renderer) caster_bind_groups: Vec<wgpu::BindGroup>,
    pub(in crate::renderer) cache_entries: Vec<LocalShadowCacheEntry>,
    pub(in crate::renderer) active_light_indices: Vec<usize>,
    pub(in crate::renderer) pending_slots: Vec<usize>,
    pub(in crate::renderer) shadowed_light_count: u32,
    pub(in crate::renderer) selection_cluster: Option<Option<usize>>,
    pub(in crate::renderer) selection_position: Option<Vec3>,
    pub(in crate::renderer) selection_serial: u64,
    pub(in crate::renderer) selection_memo: super::local_shadows::LampSelectMemo,
    pub(in crate::renderer) batch_bounds_revision: u64,
    /// Receiver-side RGB glass-caster cache, indexed by the same cubemap slot.
    pub(in crate::renderer) glass_buffer: wgpu::Buffer,
}

fn shadow_caster_bias(bevy_reverse_z: bool) -> wgpu::DepthBiasState {
    if bevy_reverse_z {
        wgpu::DepthBiasState::default()
    } else {
        wgpu::DepthBiasState {
            constant: 2,
            slope_scale: 2.0,
            clamp: 0.0,
        }
    }
}

fn create_shadow_caster_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    label: &str,
    vertex_entry: &str,
    fragment_entry: Option<&str>,
    bevy_reverse_z: bool,
    cull_mode: Option<wgpu::Face>,
    unclipped_depth: bool,
    bias: wgpu::DepthBiasState,
) -> wgpu::RenderPipeline {
    crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::ShadowCaster, &wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex_entry),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &VERTEX_ATTRIBUTES,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode,
            unclipped_depth,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(true),
            depth_compare: Some(if bevy_reverse_z {
                wgpu::CompareFunction::GreaterEqual
            } else {
                wgpu::CompareFunction::LessEqual
            }),
            stencil: wgpu::StencilState::default(),
            bias,
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: fragment_entry.map(|entry_point| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry_point),
            compilation_options: Default::default(),
            targets: &[],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

pub(in crate::renderer) fn create_shadow_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    bevy_reverse_z: bool,
    cull_mode: Option<wgpu::Face>,
    unclipped_depth: bool,
) -> wgpu::RenderPipeline {
    create_shadow_caster_pipeline(
        device, layout, shader,
        "JKA cascaded-shadow caster pipeline", "vs_main", None,
        bevy_reverse_z, cull_mode, unclipped_depth, shadow_caster_bias(bevy_reverse_z),
    )
}

pub(in crate::renderer) fn create_shadow_translucent_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    bevy_reverse_z: bool,
    unclipped_depth: bool,
) -> wgpu::RenderPipeline {
    create_shadow_caster_pipeline(
        device, layout, shader,
        "JKA filtered translucent sun-shadow caster pipeline", "vs_mask", Some("fs_translucent_shadow"),
        bevy_reverse_z, None, unclipped_depth, shadow_caster_bias(bevy_reverse_z),
    )
}

pub(in crate::renderer) fn create_sky_admission_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    bevy_reverse_z: bool,
) -> wgpu::RenderPipeline {
    create_shadow_caster_pipeline(
        device, layout, shader,
        "JKA shader-sun sky admission pipeline", "vs_sky", None,
        bevy_reverse_z, None, false, wgpu::DepthBiasState::default(),
    )
}

pub(in crate::renderer) fn create_shadow_mask_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    bevy_reverse_z: bool,
    unclipped_depth: bool,
) -> wgpu::RenderPipeline {
    // Preserve two-sided silhouettes for alpha-tested foliage and fences.
    create_shadow_caster_pipeline(
        device, layout, shader,
        "JKA alpha-tested shadow caster pipeline", "vs_mask", Some("fs_mask"),
        bevy_reverse_z, None, unclipped_depth, shadow_caster_bias(bevy_reverse_z),
    )
}

/// Cascaded receiver depth and shader-sun sky admission arrays. A parked
/// Studio scene keeps 1x1 arrays (same layers/format, so every binding stays
/// valid) instead of ~224 MiB it cannot use until it is drawn again.
#[allow(clippy::type_complexity)]
fn create_shadow_arrays(device: &wgpu::Device, size: u32) -> (
    wgpu::Texture, wgpu::TextureView, Vec<wgpu::TextureView>,
    wgpu::Texture, wgpu::TextureView, Vec<wgpu::TextureView>,
) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA cascaded sun shadow array"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: (SHADOW_CASCADES * 2 + 1) as u32,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: depth_format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let array_view = texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("JKA cascaded sun shadow array view"),
        format: Some(depth_format()),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        base_mip_level: 0,
        mip_level_count: Some(1),
        base_array_layer: 0,
        array_layer_count: Some((SHADOW_CASCADES * 2 + 1) as u32),
        aspect: wgpu::TextureAspect::DepthOnly,
        usage: Some(wgpu::TextureUsages::TEXTURE_BINDING),
    });
    let layer_views = (0..=(SHADOW_CASCADES * 2))
        .map(|cascade| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("JKA cascaded sun shadow layer"),
                format: Some(depth_format()),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_mip_level: 0,
                mip_level_count: Some(1),
                base_array_layer: cascade as u32,
                array_layer_count: Some(1),
                aspect: wgpu::TextureAspect::DepthOnly,
                usage: Some(wgpu::TextureUsages::RENDER_ATTACHMENT),
            })
        })
        .collect::<Vec<_>>();
    let sky_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA cascaded shader-sun sky admission array"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: (SHADOW_CASCADES + 1) as u32,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: depth_format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let sky_array_view = sky_texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("JKA cascaded shader-sun sky admission array view"),
        format: Some(depth_format()),
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        base_mip_level: 0,
        mip_level_count: Some(1),
        base_array_layer: 0,
        array_layer_count: Some((SHADOW_CASCADES + 1) as u32),
        aspect: wgpu::TextureAspect::DepthOnly,
        usage: Some(wgpu::TextureUsages::TEXTURE_BINDING),
    });
    let sky_layer_views = (0..=SHADOW_CASCADES)
        .map(|cascade| {
            sky_texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("JKA cascaded shader-sun sky admission layer"),
                format: Some(depth_format()),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_mip_level: 0,
                mip_level_count: Some(1),
                base_array_layer: cascade as u32,
                array_layer_count: Some(1),
                aspect: wgpu::TextureAspect::DepthOnly,
                usage: Some(wgpu::TextureUsages::RENDER_ATTACHMENT),
            })
        })
        .collect::<Vec<_>>();
    (texture, array_view, layer_views, sky_texture, sky_array_view, sky_layer_views)
}

pub(in crate::renderer) fn create_shadow_resources(
    device: &wgpu::Device,
    receiver_layout: &wgpu::BindGroupLayout,
    caster_layout: &wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    mask_pipeline: wgpu::RenderPipeline,
    bevy_pipeline: wgpu::RenderPipeline,
    bevy_mask_pipeline: wgpu::RenderPipeline,
    bevy_translucent_pipeline: wgpu::RenderPipeline,
    bevy_sky_pipeline: wgpu::RenderPipeline,
    fog_control_buffer: &wgpu::Buffer,
) -> ShadowResources {
    let (texture, array_view, layer_views, sky_texture, sky_array_view, sky_layer_views) =
        create_shadow_arrays(device, SHADOW_MAP_SIZE);

    let legacy_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("JKA cascaded sun shadow legacy comparison sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    });
    let bevy_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("JKA Bevy CSM comparison sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        compare: Some(wgpu::CompareFunction::GreaterEqual),
        ..Default::default()
    });
    let weather_fallback_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA weather-surface fallback heightfield"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    // Placeholder keeps the binding valid before the lazily built map field.
    // Once rain is first enabled this view is replaced by a second view of the
    // exact RGBA32F weather field used by GPU rain/materials (R=rain cover,
    // G=rendered topography height, B=physical upwardness, A=local basin score).
    let weather_height_view =
        weather_fallback_texture.create_view(&wgpu::TextureViewDescriptor::default());
    // Zero-initialized: no melted snow.
    let snow_melt_fallback = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("JKA snow melt mask fallback"),
        size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    }).create_view(&wgpu::TextureViewDescriptor::default());
    let weather_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("JKA weather-surface gather sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..Default::default()
    });
    let receiver = ShadowReceiverUniform {
        dynamic_coverage: [[0;4]; SHADOW_CASCADES],
        view_proj: [Mat4::IDENTITY.to_cols_array_2d(); SHADOW_CASCADES],
        split_depths: bevy_cascade_bounds(),
        light_direction_enabled: [
            FALLBACK_SUN_DIRECTION[0],
            FALLBACK_SUN_DIRECTION[1],
            FALLBACK_SUN_DIRECTION[2],
            0.0,
        ],
        params: [SHADOW_MAP_SIZE as f32, 0.00035, 0.6, 0.0],
        camera_forward: [0.0, 0.0, -1.0, 0.0],
        cascade_texel_sizes: [0.0; 4],
        bevy_params: [
            BEVY_CSM_SHADOW_DEPTH_BIAS,
            BEVY_CSM_SHADOW_NORMAL_BIAS,
            BEVY_CSM_OVERLAP_PROPORTION,
            SHADOW_CASCADES as f32,
        ],
    };
    let receiver_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("JKA cascaded sun shadow receiver uniform"),
        contents: bytemuck::bytes_of(&receiver),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let weather_surface_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("JKA weather surface uniform"),
        contents: bytemuck::bytes_of(&WeatherSurfaceUniform {
            amount_distance: [
                0.0,
                weather::RAIN_WETNESS_FADE_START,
                weather::RAIN_WETNESS_FADE_END,
                1.0,
            ],
            // The film fade is rewritten with the rest of the look on first use;
            // a non-zero range keeps the shader's smoothstep well defined until then.
            film_fade: [
                1.0,
                2.0,
                weather::RAIN_SKY_BLEND_WINDOW,
                weather::RAIN_SKY_BLEND_CEILING,
            ],
            ..bytemuck::Zeroable::zeroed()
        }),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let forward_cloud = ForwardCloudBinding::new(device);
    let tidewater_receiver = TidewaterReceiverBinding::new(device);
    let water_caustics = super::water_caustics::WaterCausticsBinding::new(device);
    let seabed = super::seabed::SeabedBinding::new(device);
    let receiver_bind_group = create_shadow_receiver_bind_group(
        device,
        receiver_layout,
        &array_view,
        &legacy_sampler,
        &sky_array_view,
        &receiver_buffer,
        fog_control_buffer,
        &weather_height_view,
        &weather_sampler,
        &weather_surface_buffer,
        &forward_cloud,
        &tidewater_receiver,
        &water_caustics,
        &snow_melt_fallback,
        &snow_melt_fallback,
        &snow_melt_fallback,
        &seabed,
    );
    /*let receiver_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("JKA cascaded sun shadow receiver bind group"),
        layout: receiver_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&array_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: receiver_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: fog_control_buffer.as_entire_binding(),
            },
        ],
    });*/
    let mut caster_buffers = Vec::with_capacity(SHADOW_CASCADES + 1);
    let mut caster_bind_groups = Vec::with_capacity(SHADOW_CASCADES + 1);
    for _ in 0..=SHADOW_CASCADES {
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA cascaded sun shadow caster uniform"),
            contents: bytemuck::bytes_of(&ShadowCasterUniform {
                view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                camera_pos_time: [0.0; 4],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA cascaded sun shadow caster bind group"),
            layout: caster_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        caster_buffers.push(buffer);
        caster_bind_groups.push(bind_group);
    }
    ShadowResources {
        _texture: texture,
        size: SHADOW_MAP_SIZE,
        _array_view: array_view,
        layer_views,
        sky_snapshot: None,
        static_cascades: [None; SHADOW_CASCADES],
        rendered_generations: [0; SHADOW_CASCADES],
        next_generation: 0,
        last_csm_mode: None,
        dynamic_sky_layers: 0,
        live_layers_initialized: 0,
        live_layers_occupied: 0,
        live_bsp_casters: [None; SHADOW_CASCADES],
        live_layer_contents: [None; SHADOW_CASCADES],
        cache_debug_epoch: std::time::Instant::now(),
        cache_debug_frames: 0,
        cache_debug_captures: 0,
        cache_debug_sky_copies: 0,
        cache_debug_live_passes: 0,
        original_sun_cache: None,
        _sky_texture: sky_texture,
        sky_array_view,
        sky_layer_views,
        legacy_sampler,
        bevy_sampler,
        _weather_fallback_texture: weather_fallback_texture,
        weather_height_view,
        rain_surface: snow_melt_fallback.clone(),
        weather_sampler,
        snow_melt_view: snow_melt_fallback.clone(),
        snow_melt_fallback,
        rain_beads: None,
        receiver_buffer,
        weather_surface_buffer,
        receiver_bind_group,
        forward_cloud,
        water_caustics,
        seabed,
        tidewater_receiver,
        caster_buffers,
        caster_bind_groups,
        pipeline,
        mask_pipeline,
        bevy_pipeline,
        bevy_mask_pipeline,
        bevy_translucent_pipeline,
        bevy_sky_pipeline,
    }
}
