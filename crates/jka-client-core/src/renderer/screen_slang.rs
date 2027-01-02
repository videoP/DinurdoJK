//! Native Slang recipes for the screen-space, post, GPU-culling, world depth
//! prepass, shadow caster, weather and light clustering passes. Each keeps its existing descriptor and falls back to it (models/native.rs).
//! `groups` mirrors the sorted bindings of the pipeline layout.
use super::native;

macro_rules! slang {
    ($path:expr) => {
        include_str!(concat!(env!("OUT_DIR"), "/djk_slang/", $path, ".slang"))
    };
}

/// The in-process compiler takes one source with no include path.
pub fn compose(source: &str) -> String {
    source
        .replace("#include \"full_compat.slang\"", slang!("bsp/full_compat"))
        .replace("#include \"tidewater_reef_receiver.slang\"", slang!("effects/tidewater_reef_receiver"))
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

/// The post layout, bindings 0 through 29 except 19.
const POST: &[u32] = &[
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29,
];

const GRASS: &[u32] = &[0, 1, 2, 3, 4, 11, 12];
/// The cascaded-shadow receiver layout.
const RECEIVER: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7];

/// Dynamic lights on models under hardware ray tracing: camera, material, local
/// lights, the RT receiver group and the shared model lighting group (rt_models.rs).
pub const RT_MODEL_GROUPS: &[&[u32]] = &[
    CAMERA,
    &[0, 1, 2, 3, 4],
    &[0, 1, 2, 4, 5, 17],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 17],
    &[4, 5, 6, 7, 8, 9, 10, 11],
];

/// Source of both RT model stages; the map-light choice is baked per pipeline.
pub fn rt_model_source(map_lights: bool) -> String {
    format!(
        "#define DJK_ENABLE_MAP_LIGHT_SIMULATION {map_lights}\n{}",
        compose(slang!("lighting/rt_models_generated"))
    )
}

/// A compute or fragment pipeline layout with bindings 0..n in one group, for the
/// passes that used to rely on wgpu's automatic layout.
pub fn single_group_layout(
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
pub const fn buffer(ty: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None }
}

#[derive(Clone, Copy)]
pub enum ScreenShader {
    SnowflowSim,
    /// Every pass of `renderer/deep_snow.rs`.
    DeepSnow,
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
    /// `DJK_SAMPLES` and `DJK_WRITE_DEPTH` (render_defined): see the shader.
    AoReceiver,
    /// `DJK_SAMPLES` (render_defined) only when the depth is multisampled.
    AoWorld,
    /// `AoWorld` with the surface's material; needs `DJK_AUTHORED` (render_defined).
    AoWorldAuthored,
    AoField,
    /// Half-resolution AO fields over the scene; `DJK_SAMPLES` as in `AoReceiver`.
    AoComposite,
    /// BSP glass transmission, and its camera-only coverage mask.
    GlassWorld,
    GlassWorldMask,
    /// Blades from the compact instance buffer, and from GPU-prepared instances.
    Grass,
    Reef,
    /// The reef's glow replay tested against the ocean's pre-surface depth copy (group 2).
    ReefGlowCopy,
    /// The corals' shadow map: the receiver, which reads the map, is not bound.
    ReefShadow,
    /// Rocks and pebbles on the ocean's bed, and their part of the corals' shadow map.
    SeabedRocks,
    SeabedRocksShadow,
    GrassPrepared,
    GrassShadow,
    /// The alpha-tested tuft caster.
    GrassTuftShadow,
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
    /// Static world depth before the main pass (world/ground_occluders.rs).
    GroundOccluder,
    /// World depth, rain, Hi-Z and sky-normal prepasses.
    DepthPrepass,
    /// Cascaded sun shadow and sky admission casters.
    ShadowCaster,
    /// Drops and splashes.
    Rain,
    Snow,
    /// Sand, dirt, gravel and leaves off the map's ground.
    GroundDebris,
    Atmosphere,
    /// The wet-lens fullscreen pass.
    RainGlass,
    SunMask,
}

impl ScreenShader {
    fn parts(self) -> (&'static str, &'static [&'static [u32]]) {
        use ScreenShader::*;
        match self {
            DeepSnow => (slang!("passes/deep_snow"), &[&[0, 1, 2, 3, 4, 5, 6, 7, 8]]),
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
            AoReceiver => (slang!("passes/ao_receiver"), &[&[0, 1]]),
            AoWorld => (slang!("passes/ao_world"), &[&[0, 1, 2, 3, 4]]),
            AoWorldAuthored => (slang!("passes/ao_world"), &[&[0, 1, 2, 3, 4], SURFACE]),
            AoField => (slang!("passes/ao_field"), &[&[0, 1, 2], &[0, 1]]),
            AoComposite => (slang!("passes/ao_composite"), &[&[0, 1, 2]]),
            // The third group is `ocean::optics::layout`.
            GlassWorld => (slang!("passes/glass_world_generated"), &[CAMERA, SURFACE, &[0, 1, 2, 3, 4, 5, 6, 7], RECEIVER]),
            GlassWorldMask => (slang!("passes/glass_world_generated"), &[CAMERA]),
            Reef => (slang!("effects/reef_generated"), &[&[0, 1, 2, 3, 4, 5, 6, 7], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]]),
            SeabedRocks => (slang!("effects/seabed_rocks"), &[&[0, 1], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]]),
            SeabedRocksShadow => (slang!("effects/seabed_rocks"), &[&[0, 1]]),
            ReefShadow => (slang!("effects/reef_generated"), &[&[0, 1, 2, 3, 4, 5, 6, 7]]),
            ReefGlowCopy => (slang!("effects/reef_generated"), &[&[0, 1, 2, 3, 4, 5, 6, 7], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], &[0]]),
            Grass => (slang!("effects/grass_generated"), &[CAMERA, GRASS, RECEIVER, &[0]]),
            GrassPrepared => (slang!("effects/grass_prepared_generated"), &[CAMERA, GRASS, RECEIVER, &[0]]),
            GrassShadow => (slang!("effects/grass_shadow_generated"), &[&[0], &[0]]),
            GrassTuftShadow => (slang!("effects/grass_tuft_shadow_generated"), &[&[0], &[0], GRASS]),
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
            GroundOccluder => (slang!("passes/ground_occluder"), &[CAMERA]),
            DepthPrepass => (slang!("lighting/depth_prepass"), &[CAMERA, SURFACE, &[0, 1, 2]]),
            ShadowCaster => (slang!("lighting/shadow"), &[&[0], SURFACE]),
            Rain => (slang!("sky_weather/rain"), &[CAMERA, &[0, 1, 2, 3, 4, 5, 6]]),
            Snow => (slang!("sky_weather/snow"), &[CAMERA, &[0, 1]]),
            GroundDebris => (slang!("sky_weather/ground_debris"), &[CAMERA, &[0, 1, 2, 3, 4, 5]]),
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
pub enum ComputeShader {
    AutoExposure,
    HizBuild,
    HizReduce,
    /// Both entries, `cs_main` and `cs_early`.
    GpuCull,
    RainSim,
    SnowSim,
    GroundDebrisSim,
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
    /// Ponlai's display grade as one table for its cached sky.
    PonlaiGradeTable,
    /// Streamed HMM vertex distance fade.
    HmmFade,
    /// Same-surface filter of the live surfel lightmap atlas.
    SurfelAtlasFilter,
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
            RainSim => (slang!("sky_weather/rain_sim"), &[&[0, 1, 2, 3, 4, 5, 6, 7]], (128, 1, 1)),
            SnowSim => (slang!("sky_weather/snow_sim"), &[&[0, 1, 2, 3, 4]], (128, 1, 1)),
            GroundDebrisSim => (slang!("sky_weather/ground_debris_sim"), &[&[0, 1, 2, 3, 4, 5]], (64, 1, 1)),
            ClusterLights => (slang!("lighting/cluster_lights"), &[CAMERA, &[0, 1, 2]], (64, 1, 1)),
            GrassPrepare => (slang!("effects/grass_prepare_generated"), &[GRASS, &[0, 1, 2, 3], RECEIVER], (64, 1, 1)),
            GrassRelight => (slang!("effects/grass_relight_generated"), &[&[0, 1, 2, 3]], (64, 1, 1)),
            InlineTransform => (slang!("passes/inline_transform_generated"), &[&[0, 1, 2]], (64, 1, 1)),
            FroxelFog => (slang!("passes/froxel_fog_generated"), &[&[0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13]], (8, 8, 1)),
            GlassEdges => (slang!("passes/glass_edges_generated"), &[&[0, 1, 2, 3, 4, 5]], (8, 8, 1)),
            GlassBoundsReduce => (slang!("passes/glass_bounds_generated"), &[&[0, 1, 2, 3, 4]], (16, 16, 1)),
            GlassBoundsFinalize => (slang!("passes/glass_bounds_generated"), &[&[0, 1, 2, 3, 4]], (1, 1, 1)),
            LightmapCompose => (
                slang!("passes/lightmap_compose_generated"),
                &[&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]],
                (8, 8, 1),
            ),
            VertexSky => (slang!("passes/vertex_sky_generated"), &[&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]], (64, 1, 1)),
            PonlaiGradeTable => (slang!("passes/ponlai_grade_table"), &[&[0, 1, 2, 3]], (4, 4, 4)),
            SurfelAtlasFilter => (slang!("lighting/surfel_atlas_filter"), &[&[0, 1, 2, 3, 4]], (64, 1, 1)),
            HmmFade => (slang!("passes/hmm_fade_generated"), &[&[0, 1, 2, 3]], (64, 1, 1)),
        }
    }
}

pub fn render(
    device: &wgpu::Device,
    shader: ScreenShader,
    desc: &wgpu::RenderPipelineDescriptor<'_>,
) -> wgpu::RenderPipeline {
    render_defined(device, shader, "", desc)
}

/// `defines` are `#define` lines for the numbers a pass bakes into its WGSL.
pub fn render_defined(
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

pub fn compute(
    device: &wgpu::Device,
    shader: ComputeShader,
    desc: &wgpu::ComputePipelineDescriptor<'_>,
) -> wgpu::ComputePipeline {
    let (source, groups, workgroup) = shader.parts();
    let source = compose(source);
    native::compute(device, &source, groups, workgroup, desc)
}

#[derive(Clone, Copy, PartialEq)]
pub enum SurfelShader {
    Core,
    Screen,
    Live,
    Entity,
    Atlas,
    Material,
    Probes,
}

/// What the adapter supports, which decides the surfel modules' variants.
#[derive(Clone, Copy)]
pub struct SurfelVariant {
    /// Depth moments in a filtered texture atlas instead of a buffer.
    pub moments_atlas: bool,
    /// Storage format of the gathered light and its denoised history.
    pub image_format: wgpu::TextureFormat,
}

/// The passes that rely on a pipeline's own bind group layouts (`compute_layouts.rs`).
pub struct ComputeProgram {
    name: &'static str,
    slang: String,
    gi_format: wgpu::TextureFormat,
}

impl ComputeProgram {
    pub fn new(name: &'static str, slang: &str) -> Self {
        Self { name, slang: compose(slang), gi_format: wgpu::TextureFormat::Rgba16Float }
    }

    pub fn pipeline(&self, device: &wgpu::Device, entry: &str) -> wgpu::ComputePipeline {
        let layout = super::compute_layouts::find(self.name, entry, self.gi_format)
            .unwrap_or_else(|| panic!("{} {entry} has no row in compute_layouts.rs", self.name));
        let groups: Vec<_> = layout.groups.iter()
            .map(|entries| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(entry), entries }))
            .collect();
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(entry),
            bind_group_layouts: &groups.iter().map(Some).collect::<Vec<_>>(),
            immediate_size: 0,
        });
        let bindings: Vec<Vec<u32>> = layout.groups.iter()
            .map(|entries| entries.iter().map(|item| item.binding).collect())
            .collect();
        let bindings: Vec<&[u32]> = bindings.iter().map(Vec::as_slice).collect();
        let cache = crate::pipeline_cache::get();
        native::compute(device, &self.slang, &bindings, layout.workgroup, &wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: Some(&pipeline_layout),
            module: &super::slang_source::no_module(device),
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: cache.as_ref(),
        })
    }
}

pub fn surfel_program(shader: SurfelShader, variant: SurfelVariant) -> ComputeProgram {
    use SurfelShader::*;
    macro_rules! pick {
        ($name:literal) => {
            if variant.moments_atlas {
                (concat!("surfel_", $name, "_texture"), slang!(concat!("lighting/surfel_", $name, "_texture_generated")))
            } else {
                (concat!("surfel_", $name, "_buffer"), slang!(concat!("lighting/surfel_", $name, "_buffer_generated")))
            }
        };
    }
    let (name, source) = match shader {
        Core => pick!("core"),
        Screen => pick!("screen"),
        Live => pick!("live"),
        Entity => pick!("entity"),
        Atlas => pick!("atlas"),
        Material => pick!("material"),
        Probes => pick!("probes"),
    };
    let mut program = ComputeProgram::new(name, source);
    program.gi_format = variant.image_format;
    if shader == Screen && variant.image_format != wgpu::TextureFormat::Rg11b10Ufloat {
        program.slang.insert_str(0, "#define DJK_GI_FORMAT \"rgba16f\"\n");
    }
    program
}

/// The radiance cascades compute modules.
#[derive(Clone, Copy)]
pub enum RcShader {
    TraceBakeCached,
    Forward,
    Receivers,
}

pub fn rc_program(shader: RcShader) -> ComputeProgram {
    match shader {
        RcShader::TraceBakeCached => ComputeProgram::new("rc_trace", slang!("lighting/rc_trace_bake_cached_generated")),
        RcShader::Forward => ComputeProgram::new("rc_forward", slang!("lighting/rc_forward_generated")),
        RcShader::Receivers => ComputeProgram::new("rc_receivers", slang!("lighting/rc_receivers_generated")),
    }
}
