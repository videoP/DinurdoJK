//! Native Slang recipes for the screen-space, post, GPU-culling, world depth
//! prepass, shadow caster, weather and light clustering passes. Each keeps its existing descriptor and falls back to it (models/native.rs).
//! `groups` mirrors the sorted bindings of the pipeline layout.
use super::models::native;
use super::world::shader_input::{log_slang_fallback, SlangFallback};

macro_rules! slang {
    ($path:literal) => {
        include_str!(concat!(env!("OUT_DIR"), "/djk_slang/", $path, ".slang"))
    };
}

/// The in-process compiler takes one source with no include path.
pub(in crate::renderer) fn compose(source: &str) -> String {
    source
        .replace("#include \"full_compat.slang\"", slang!("bsp/full_compat"))
        // Private in a private build, an identity stub otherwise.
        .replace("// DJK_NINJA_DEMO_FILM", jka_ninja::flame_demo_film_slang())
        .replace("#include \"fullscreen.slang\"", slang!("post_ui/fullscreen"))
        .replace("#include \"color.slang\"", slang!("post_ui/color"))
        .replace(
            "#include \"post_translation_ops.slang\"",
            slang!("post_ui/post_translation_ops"),
        )
        .replace("#include \"abi.slang\"", slang!("lighting/abi"))
        // Keep private grass templates compatible with the RGB ambient slots.
        .replace("float3(grass.relight.y)", "grass.relight.yzw")
}

/// `crate::foliage::camera_layout_entries`.
const CAMERA: &[u32] = &[0, 1, 2, 3, 4];
/// The BSP surface layout: bindings 0 through 36 without gaps.
const SURFACE: &[u32] = &[
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36,
];

/// The post layout, bindings 0 through 28 without gaps.
const POST: &[u32] = &[
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29,
];

/// The grass layout, and the private blade material layout that replaces it.
const GRASS: &[u32] = &[0, 1, 2, 3, 4, 11, 12];
const NINJA_GRASS: &[u32] = &[0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11, 12];
/// The cascaded-shadow receiver layout.
const RECEIVER: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7];

/// Index into `jka_ninja::grass_slang`; empty (so the WGSL path is kept) in a public build.
fn ninja_grass(pass: usize) -> &'static str {
    jka_ninja::grass_slang().map_or("", |sources| sources[pass])
}

/// Dynamic lights on models under hardware ray tracing: camera, material, local
/// lights, the RT receiver group and the shared model lighting group (rt_models.rs).
pub(crate) const RT_MODEL_GROUPS: &[&[u32]] = &[
    CAMERA,
    &[0, 1, 2, 3],
    &[0, 1, 2, 4, 5, 17],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 17],
    &[4, 5, 6, 7, 8, 9, 10, 11],
];

/// Source of both RT model stages; the map-light choice is baked per pipeline.
pub(crate) fn rt_model_source(map_lights: bool) -> String {
    format!(
        "#define DJK_ENABLE_MAP_LIGHT_SIMULATION {map_lights}\n{}",
        compose(slang!("lighting/rt_models_generated"))
    )
}

/// A compute or fragment pipeline layout with bindings 0..n in one group, for the
/// passes that used to rely on wgpu's automatic layout.
pub(crate) fn single_group_layout(
    device: &wgpu::Device,
    label: &str,
    visibility: wgpu::ShaderStages,
    bindings: &[wgpu::BindingType],
) -> wgpu::PipelineLayout {
    let entries: Vec<_> = bindings
        .iter()
        .enumerate()
        .map(|(binding, &ty)| wgpu::BindGroupLayoutEntry { binding: binding as u32, visibility, ty, count: None })
        .collect();
    let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    });
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(&group)],
        immediate_size: 0,
    })
}

/// A buffer binding for `single_group_layout`.
pub(crate) const fn buffer(ty: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None }
}

#[derive(Clone, Copy)]
pub(crate) enum ScreenShader {
    SnowflowSim,
    /// The BRDF integration table (no bindings).
    CubemapBrdf,
    /// Reflection cubemap downsample and prefilter.
    CubemapFilter,
    PlanarMask,
    /// r_showtris overlay, surface inspector, trigger/clip volumes and sun rays.
    Wireframe,
    SurfaceInspector,
    VolumeDebug,
    PlanarDebug,
    CompanionBlit,
    ComplexityComposite,
    /// The grid-textured collision world.
    CollisionWorld,
    RcPreview,
    RcSkyBake,
    RcAtmosphereSky,
    SpectatorOutline,
    DlssCopy,
    /// Needs `DJK_FACTOR` (render_defined).
    PhotoDownsample,
    /// Needs `DJK_SAMPLES` (render_defined).
    PhotoProjection,
    AoField,
    /// Needs `DJK_SAMPLES` (render_defined).
    AoFieldMsaa,
    ReefAo,
    ReefAoMsaa,
    /// BSP glass transmission, and its camera-only coverage mask.
    GlassWorld,
    GlassWorldMask,
    /// Blades from the compact instance buffer, and from GPU-prepared instances.
    Grass,
    Reef,
    /// The reef's glow replay tested against the ocean's pre-surface depth copy (group 2).
    ReefGlowCopy,
    GrassPrepared,
    GrassShadow,
    /// The alpha-tested tuft caster.
    GrassTuftShadow,
    /// The private blade material variants of the three passes above.
    NinjaGrass,
    NinjaGrassPrepared,
    NinjaGrassShadow,
    /// post.wgsl: the main post pass, TAA, thermal, rain-only, clouds and global fog.
    /// Group 1 is the cloud resolve or Tesseract reconstruction sources.
    Post,
    /// The regional ray-traced temporal resolve variant of the post shader.
    RtTaa,
    Gamma,
    Bloom,
    Dof,
    SsaoTemporal,
    SsrTemporal,
    SsrVisibility,
    SsrVisibilityMsaa,
    CullDebug,
    /// World depth, rain, Hi-Z and sky-normal prepasses.
    DepthPrepass,
    /// Cascaded sun shadow and sky admission casters.
    ShadowCaster,
    /// Drops and splashes.
    Rain,
    Snow,
    /// Motes and wisps.
    WindVisuals,
    Atmosphere,
    /// The wet-lens fullscreen pass.
    RainGlass,
    SunMask,
}

impl ScreenShader {
    fn parts(self) -> (&'static str, &'static [&'static [u32]]) {
        use ScreenShader::*;
        match self {
            SnowflowSim => (slang!("passes/snowflow_sim_generated"), &[&[0, 1, 2, 3]]),
            CubemapBrdf => (slang!("passes/cubemap_filter_generated"), &[]),
            CubemapFilter => (slang!("passes/cubemap_filter_generated"), &[&[0, 1, 2]]),
            PlanarMask => (slang!("passes/planar_mask"), &[]),
            Wireframe => (slang!("passes/wireframe_generated"), &[CAMERA]),
            SurfaceInspector => (slang!("passes/surface_inspector_generated"), &[CAMERA]),
            VolumeDebug => (slang!("passes/volume_debug_generated"), &[CAMERA]),
            PlanarDebug => (slang!("passes/planar_debug_generated"), &[&[0, 1, 2]]),
            CompanionBlit => (slang!("passes/companion_blit_generated"), &[&[0]]),
            ComplexityComposite => (slang!("passes/complexity_composite_generated"), &[&[0]]),
            CollisionWorld => (slang!("passes/collision_world_generated"), &[CAMERA, &[0, 1, 2]]),
            SpectatorOutline => (slang!("passes/spectator_highlight_generated"), &[&[0, 1]]),
            DlssCopy => (slang!("passes/dlss_copy_generated"), &[&[0]]),
            PhotoDownsample => (slang!("passes/photo_downsample_generated"), &[&[0]]),
            PhotoProjection => (slang!("passes/photo_projection_generated"), &[&[0, 1, 2]]),
            AoField => (slang!("passes/ao_field_generated"), &[&[0, 1], &[0, 1]]),
            ReefAo => (slang!("passes/reef_ao_generated"), &[&[0, 1], &[0, 1]]),
            ReefAoMsaa => (slang!("passes/reef_ao_msaa_generated"), &[&[0, 1], &[0, 1]]),
            AoFieldMsaa => (slang!("passes/ao_field_msaa_generated"), &[&[0, 1], &[0, 1]]),
            // The third group is `ocean::optics::layout`.
            GlassWorld => (slang!("passes/glass_world_generated"), &[CAMERA, SURFACE, &[0, 1, 2, 3, 4, 5, 6, 7]]),
            GlassWorldMask => (slang!("passes/glass_world_generated"), &[CAMERA]),
            Reef => (slang!("effects/reef_generated"), &[&[0, 1, 2, 3, 4, 5, 6], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]]),
            ReefGlowCopy => (slang!("effects/reef_generated"), &[&[0, 1, 2, 3, 4, 5, 6], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10], &[0]]),
            Grass => (slang!("effects/grass_generated"), &[CAMERA, GRASS, RECEIVER, &[0]]),
            GrassPrepared => (slang!("effects/grass_prepared_generated"), &[CAMERA, GRASS, RECEIVER, &[0]]),
            GrassShadow => (slang!("effects/grass_shadow_generated"), &[&[0], &[0]]),
            GrassTuftShadow => (slang!("effects/grass_tuft_shadow_generated"), &[&[0], &[0], GRASS]),
            NinjaGrass => (ninja_grass(0), &[CAMERA, NINJA_GRASS, RECEIVER, &[0]]),
            NinjaGrassPrepared => (ninja_grass(1), &[CAMERA, NINJA_GRASS, RECEIVER, &[0]]),
            NinjaGrassShadow => (ninja_grass(2), &[&[0], &[0], NINJA_GRASS]),
            Post => (slang!("post_ui/post_generated"), &[POST, &[0, 1]]),
            RtTaa => (slang!("post_ui/rt_taa_generated"), &[POST, &[0, 1, 2]]),
            Gamma => (slang!("post_ui/post_gamma"), &[&[0, 1, 2, 3, 4, 5, 6]]),
            Bloom => (slang!("post_ui/bloom"), &[&[0, 1, 2, 3]]),
            Dof => (slang!("post_ui/dof"), &[&[0, 1, 2, 3]]),
            SsaoTemporal => (slang!("post_ui/ssao_temporal"), &[&[0, 1, 2, 3]]),
            SsrTemporal => (
                slang!("post_ui/ssr_temporal"),
                &[&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]],
            ),
            SsrVisibility => (slang!("post_ui/ssr_visibility"), &[&[0, 1]]),
            SsrVisibilityMsaa => (slang!("post_ui/ssr_visibility_msaa"), &[&[0, 1]]),
            CullDebug => (slang!("lighting/cull_debug"), &[CAMERA, &[0]]),
            DepthPrepass => (slang!("lighting/depth_prepass"), &[CAMERA, SURFACE, &[0, 1, 2]]),
            ShadowCaster => (slang!("lighting/shadow"), &[&[0], SURFACE]),
            Rain => (slang!("sky_weather/rain"), &[CAMERA, &[0, 1]]),
            Snow => (slang!("sky_weather/snow"), &[CAMERA, &[0, 1]]),
            WindVisuals => (slang!("sky_weather/wind_visuals"), &[CAMERA, &[0, 1, 2, 3]]),
            Atmosphere => (slang!("sky_weather/atmosphere"), &[CAMERA, &[0]]),
            RainGlass => (slang!("sky_weather/rain_glass"), &[&[0, 1, 2, 3, 4, 5]]),
            SunMask => (slang!("lighting/sun_mask"), &[&[0, 1, 2]]),
            RcPreview => (slang!("lighting/rc_preview_generated"), &[&[0, 1]]),
            RcSkyBake => (slang!("lighting/rc_sky_bake_generated"), &[&[0, 1, 2, 3, 4, 5, 6]]),
            RcAtmosphereSky => (slang!("lighting/rc_atmosphere_sky"), &[&[0, 1, 2]]),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ComputeShader {
    AutoExposure,
    HizBuild,
    HizReduce,
    /// Both entries, `cs_main` and `cs_early`.
    GpuCull,
    RainSim,
    SnowSim,
    RainHazeMask,
    ClusterLights,
    GrassPrepare,
    GrassRelight,
    InlineTransform,
    FroxelFog,
    /// Both entries, `seed_edges` and `jump_edges`.
    GlassEdges,
    GlassBoundsReduce,
    GlassBoundsFinalize,
    LightmapCompose,
    VertexSky,
    /// Hardware RT local-light visibility cache.
    RtLocalRate,
    /// Streamed HMM vertex distance fade.
    HmmFade,
}

impl ComputeShader {
    fn parts(self) -> (&'static str, &'static [&'static [u32]], (u32, u32, u32)) {
        use ComputeShader::*;
        match self {
            AutoExposure => (slang!("post_ui/auto_exposure"), &[&[0, 1, 2]], (16, 16, 1)),
            HizBuild => (slang!("lighting/hiz_build"), &[&[0, 1]], (8, 8, 1)),
            HizReduce => (slang!("lighting/hiz_reduce"), &[&[0, 1]], (8, 8, 1)),
            GpuCull => (
                slang!("lighting/gpu_cull"),
                &[CAMERA, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]],
                (64, 1, 1),
            ),
            RainSim => (slang!("sky_weather/rain_sim"), &[&[0, 1, 2, 3, 4, 5, 6]], (128, 1, 1)),
            SnowSim => (slang!("sky_weather/snow_sim"), &[&[0, 1, 2, 3, 4]], (128, 1, 1)),
            RainHazeMask => (slang!("sky_weather/rain_haze_mask"), &[&[0, 1, 2, 3, 4, 5]], (8, 8, 1)),
            ClusterLights => (slang!("lighting/cluster_lights"), &[CAMERA, &[0, 1, 2]], (64, 1, 1)),
            GrassPrepare => (slang!("effects/grass_prepare_generated"), &[GRASS, &[0, 1, 2, 3], RECEIVER], (64, 1, 1)),
            GrassRelight => (slang!("effects/grass_relight_generated"), &[&[0, 1, 2, 3]], (64, 1, 1)),
            InlineTransform => (slang!("passes/inline_transform_generated"), &[&[0, 1, 2]], (64, 1, 1)),
            FroxelFog => (slang!("passes/froxel_fog_generated"), &[&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]], (8, 8, 1)),
            GlassEdges => (slang!("passes/glass_edges_generated"), &[&[0, 1, 2, 3, 4, 5]], (8, 8, 1)),
            GlassBoundsReduce => (slang!("passes/glass_bounds_generated"), &[&[0, 1, 2, 3, 4]], (16, 16, 1)),
            GlassBoundsFinalize => (slang!("passes/glass_bounds_generated"), &[&[0, 1, 2, 3, 4]], (1, 1, 1)),
            LightmapCompose => (
                slang!("passes/lightmap_compose_generated"),
                &[&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]],
                (8, 8, 1),
            ),
            VertexSky => (slang!("passes/vertex_sky_generated"), &[&[0, 1, 2, 3, 4, 5]], (64, 1, 1)),
            HmmFade => (slang!("passes/hmm_fade_generated"), &[&[0, 1, 2, 3]], (64, 1, 1)),
            RtLocalRate => (
                slang!("lighting/rt_local_rate_generated"),
                &[CAMERA, &[0, 1, 2, 3, 4, 5, 6, 7, 8], &[8, 9, 10, 11, 12, 13, 14]],
                (8, 8, 1),
            ),
        }
    }
}

pub(crate) fn render(
    device: &wgpu::Device,
    shader: ScreenShader,
    desc: &wgpu::RenderPipelineDescriptor<'_>,
) -> wgpu::RenderPipeline {
    render_defined(device, shader, "", desc)
}

/// `defines` are `#define` lines for the numbers a pass bakes into its WGSL.
pub(crate) fn render_defined(
    device: &wgpu::Device,
    shader: ScreenShader,
    defines: &str,
    desc: &wgpu::RenderPipelineDescriptor<'_>,
) -> wgpu::RenderPipeline {
    let (source, groups) = shader.parts();
    let source = format!("{defines}{}", compose(source));
    let recipe = native::Recipe { tidewater: false, vertex: &source,
        fragment: &source,
        groups,
    };
    native::render(device, recipe, desc)
}

pub(crate) fn compute(
    device: &wgpu::Device,
    shader: ComputeShader,
    desc: &wgpu::ComputePipelineDescriptor<'_>,
) -> wgpu::ComputePipeline {
    let (source, groups, workgroup) = shader.parts();
    let source = compose(source);
    native::compute(device, &source, groups, workgroup, desc)
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum SurfelShader {
    Core,
    Screen,
    Live,
    Entity,
    Atlas,
    Material,
    Probes,
}

/// The port of one surfel GI module, matching the moments storage and the image
/// format already chosen in its WGSL.
fn surfel_source(shader: SurfelShader, wgsl: &str) -> String {
    use SurfelShader::*;
    macro_rules! pair {
        ($texture:literal, $buffer:literal) => {
            (slang!($texture), slang!($buffer))
        };
    }
    let (texture, buffer) = match shader {
        Core => pair!("lighting/surfel_core_texture_generated", "lighting/surfel_core_buffer_generated"),
        Screen => pair!("lighting/surfel_screen_texture_generated", "lighting/surfel_screen_buffer_generated"),
        Live => pair!("lighting/surfel_live_texture_generated", "lighting/surfel_live_buffer_generated"),
        Entity => pair!("lighting/surfel_entity_texture_generated", "lighting/surfel_entity_buffer_generated"),
        Atlas => pair!("lighting/surfel_atlas_texture_generated", "lighting/surfel_atlas_buffer_generated"),
        Material => pair!("lighting/surfel_material_texture_generated", "lighting/surfel_material_buffer_generated"),
        Probes => pair!("lighting/surfel_probes_texture_generated", "lighting/surfel_probes_buffer_generated"),
    };
    let source = compose(if wgsl.contains("var moments_storage") { texture } else { buffer });
    if shader == Screen && !wgsl.contains("rg11b10ufloat") {
        format!("#define DJK_GI_FORMAT \"rgba16f\"\n{source}")
    } else {
        source
    }
}

/// A WGSL compute module together with its Slang port.
pub(crate) struct ComputeProgram {
    wgsl: String,
    slang: String,
    module: wgpu::ShaderModule,
}

impl ComputeProgram {
    pub(crate) fn new(device: &wgpu::Device, label: &str, wgsl: String, slang: String) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(wgsl.as_str().into()),
        });
        Self { wgsl, slang, module }
    }

    /// For a pass that relies on `layout: None`.
    pub(crate) fn pipeline(&self, device: &wgpu::Device, entry: &str) -> wgpu::ComputePipeline {
        if self.slang.is_empty() {
            let reflected=reflect_compute(device,&self.wgsl,entry).ok();
            let cache=crate::pipeline_cache::get();
            return device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:Some(entry),layout:reflected.as_ref().map(|(layout,_,_)|layout),module:&self.module,entry_point:Some(entry),compilation_options:Default::default(),cache:cache.as_ref()});
        }
        auto_layout_compute(device, &self.slang, &self.wgsl, &self.module, entry)
    }

    /// For a pass with its own layout; `groups` are its sorted bindings.
    pub(crate) fn pipeline_with(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        groups: &[&[u32]],
        workgroup: (u32, u32, u32),
        entry: &str,
    ) -> wgpu::ComputePipeline {
        let cache = crate::pipeline_cache::get();
        let desc = wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: Some(layout),
            module: &self.module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: cache.as_ref(),
        };
        native::compute(device, &self.slang, groups, workgroup, &desc)
    }
}

pub(crate) fn surfel_program(
    device: &wgpu::Device,
    label: &str,
    shader: SurfelShader,
    wgsl: String,
) -> ComputeProgram {
    let slang = surfel_source(shader, &wgsl);
    ComputeProgram::new(device, label, wgsl, slang)
}

/// The radiance cascades compute modules.
#[derive(Clone, Copy)]
pub(crate) enum RcShader {
    TraceBakeCached,
    Forward,
    Receivers,
}

pub(crate) fn rc_program(
    device: &wgpu::Device,
    label: &str,
    shader: RcShader,
    wgsl: String,
) -> ComputeProgram {
    let slang = compose(match shader {
        RcShader::TraceBakeCached => slang!("lighting/rc_trace_bake_cached_generated"),
        RcShader::Forward => slang!("lighting/rc_forward_generated"),
        RcShader::Receivers => slang!("lighting/rc_receivers_generated"),
    });
    ComputeProgram::new(device, label, wgsl, slang)
}

/// A compute pipeline for a pass that relies on `layout: None`. The native stage
/// cannot take part in wgpu's derivation, so the same layouts are written out
/// from the WGSL; `get_bind_group_layout` keeps working for the callers.
fn auto_layout_compute(
    device: &wgpu::Device,
    slang: &str,
    wgsl: &str,
    module: &wgpu::ShaderModule,
    entry: &str,
) -> wgpu::ComputePipeline {
    let cache = crate::pipeline_cache::get();
    let mut desc = wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: None,
        module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: cache.as_ref(),
    };
    match reflect_compute(device, wgsl, entry) {
        Ok((layout, groups, workgroup)) => {
            desc.layout = Some(&layout);
            let groups: Vec<&[u32]> = groups.iter().map(Vec::as_slice).collect();
            native::compute(device, slang, &groups, workgroup, &desc)
        }
        Err(error) => {
            log_slang_fallback(SlangFallback::Failed, &format!("compute {entry} layout: {error}"));
            device.create_compute_pipeline(&desc)
        }
    }
}

type Reflected = (wgpu::PipelineLayout, Vec<Vec<u32>>, (u32, u32, u32));

/// Mirror of wgpu-core's derivation (validation.rs::derive_binding_type) for one
/// compute entry; minimum sizes are left to the draw-time check.
fn reflect_compute(device: &wgpu::Device, wgsl: &str, entry: &str) -> Result<Reflected, String> {
    let module = naga::front::wgsl::parse_str(wgsl).map_err(|error| error.to_string())?;
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map_err(|error| error.to_string())?;
    let index = module
        .entry_points
        .iter()
        .position(|point| point.name == entry && point.stage == naga::ShaderStage::Compute)
        .ok_or("no such compute entry")?;
    let usage = info.get_entry_point(index);
    let mut groups: Vec<Vec<wgpu::BindGroupLayoutEntry>> = Vec::new();
    for (handle, global) in module.global_variables.iter() {
        let Some(binding) = global.binding.as_ref() else { continue };
        if usage[handle].is_empty() {
            continue;
        }
        let sampled = usage.sampling_set.iter().any(|key| key.image == handle);
        let group = binding.group as usize;
        if groups.len() <= group {
            groups.resize_with(group + 1, Vec::new);
        }
        groups[group].push(wgpu::BindGroupLayoutEntry {
            binding: binding.binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: binding_type(&module, global, sampled)?,
            count: None,
        });
    }
    for entries in &mut groups {
        entries.sort_by_key(|entry| entry.binding);
    }
    let layouts: Vec<_> = groups
        .iter()
        .map(|entries| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(entry),
                entries,
            })
        })
        .collect();
    let layouts: Vec<_> = layouts.iter().map(Some).collect();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(entry),
        bind_group_layouts: &layouts,
        immediate_size: 0,
    });
    let bindings = groups
        .iter()
        .map(|entries| entries.iter().map(|entry| entry.binding).collect())
        .collect();
    let [x, y, z] = module.entry_points[index].workgroup_size;
    Ok((layout, bindings, (x, y, z)))
}

fn binding_type(
    module: &naga::Module,
    global: &naga::GlobalVariable,
    sampled: bool,
) -> Result<wgpu::BindingType, String> {
    use naga::{ImageClass, ImageDimension, StorageAccess, TypeInner};
    match global.space {
        naga::AddressSpace::Uniform => return Ok(buffer(wgpu::BufferBindingType::Uniform)),
        naga::AddressSpace::Storage { access } => {
            return Ok(buffer(wgpu::BufferBindingType::Storage {
                read_only: access == StorageAccess::LOAD,
            }));
        }
        _ => {}
    }
    Ok(match module.types[global.ty].inner {
        TypeInner::Sampler { comparison } => wgpu::BindingType::Sampler(if comparison {
            wgpu::SamplerBindingType::Comparison
        } else {
            wgpu::SamplerBindingType::Filtering
        }),
        TypeInner::AccelerationStructure { vertex_return } => {
            wgpu::BindingType::AccelerationStructure { vertex_return }
        }
        TypeInner::Image { dim, arrayed, class } => {
            let view_dimension = match (dim, arrayed) {
                (ImageDimension::D1, _) => wgpu::TextureViewDimension::D1,
                (ImageDimension::D2, false) => wgpu::TextureViewDimension::D2,
                (ImageDimension::D2, true) => wgpu::TextureViewDimension::D2Array,
                (ImageDimension::D3, _) => wgpu::TextureViewDimension::D3,
                (ImageDimension::Cube, false) => wgpu::TextureViewDimension::Cube,
                (ImageDimension::Cube, true) => wgpu::TextureViewDimension::CubeArray,
            };
            match class {
                ImageClass::Sampled { kind, multi } => wgpu::BindingType::Texture {
                    sample_type: match kind {
                        naga::ScalarKind::Sint => wgpu::TextureSampleType::Sint,
                        naga::ScalarKind::Uint => wgpu::TextureSampleType::Uint,
                        _ => wgpu::TextureSampleType::Float { filterable: sampled },
                    },
                    view_dimension,
                    multisampled: multi,
                },
                ImageClass::Depth { multi } => wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension,
                    multisampled: multi,
                },
                ImageClass::Storage { format, access } => wgpu::BindingType::StorageTexture {
                    access: if access == StorageAccess::LOAD {
                        wgpu::StorageTextureAccess::ReadOnly
                    } else if access == StorageAccess::STORE {
                        wgpu::StorageTextureAccess::WriteOnly
                    } else {
                        wgpu::StorageTextureAccess::ReadWrite
                    },
                    format: storage_format(format)?,
                    view_dimension,
                },
                ImageClass::External => return Err("external texture".into()),
            }
        }
        _ => return Err(format!("unsupported binding {:?}", global.name)),
    })
}

/// The storage formats the passes using `auto_layout_compute` declare.
fn storage_format(format: naga::StorageFormat) -> Result<wgpu::TextureFormat, String> {
    use naga::StorageFormat as S;
    use wgpu::TextureFormat as T;
    Ok(match format {
        S::R16Float => T::R16Float,
        S::R32Float => T::R32Float,
        S::R32Uint => T::R32Uint,
        S::Rg16Float => T::Rg16Float,
        S::Rg32Float => T::Rg32Float,
        S::Rg11b10Ufloat => T::Rg11b10Ufloat,
        S::Rgba8Unorm => T::Rgba8Unorm,
        S::Rgba16Float => T::Rgba16Float,
        S::Rgba32Float => T::Rgba32Float,
        S::Rgba32Uint => T::Rgba32Uint,
        _ => return Err(format!("unmapped storage format {format:?}")),
    })
}
