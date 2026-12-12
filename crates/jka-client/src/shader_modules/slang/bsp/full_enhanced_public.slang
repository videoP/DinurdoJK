// WP01 full source candidate; enhanced_public.wgsl
// WGSL column vectors represented as Slang rows. Compile with -matrix-layout-row-major.
// Only requested BSP entry points emitted; shared helpers retain original code.
#include "full_compat.slang"

struct Camera {
    float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    float4x4 unjittered_view_proj;
    float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;
};

struct Material {
    uint4 header;
    float4 vector_s;
    float4 vector_t;
    float4 mods[8];
    float4 color;
    float4 params;
    float4 pbr_params0;
    float4 pbr_params1;
    float4 reflection_probe;
    float4 planar_plane;
    float4 wave_rgb;
    float4 wave_alpha;
    uint4 wave_funcs;
    float4 ocean_color;
    float4 ocean_material;
    float4 ocean_waves;
    float4 ocean_blend_color;
    float4 deform_move_vector;
    float4 deform_move_wave;
};

struct PlanarReflectionSettings {
    float4 planes[4];
    float4 viewport;
    float4 debug;
};

struct PointLight {
    float4 position_radius;
    float4 color_intensity;
    float4 emitter;
    float4 shape;
    float4 shadow;
};

struct ClusterRecord {
    uint count;
    uint indices[64];
};

struct LightingSettings {
    uint4 values;
    uint4 local_shadows;
    uint4 feature_flags;
    float4 map_ambient;
    float4 map_minlight;
    float4 baked_sun_direction_strength;
    float4 baked_sun_radiance;
    float4x4 original_sun_shadow_view_proj;
    float4 original_sun_shadow_params;
    float4 baked_indirect_adjust;
    float4 baked_indirect_curve;
    uint4 baked_sun_debug_mode;
    float4 runtime_sun_direction;
    float4 runtime_sun_radiance;
};

struct PbrSettings {
    uint4 values;
    float4 deluxe;
};

struct StaticLightGridSettings {
    float4 origin_enabled;
    float4 inv_size;
    float4 bounds;
};

struct IrradianceVolumeSettings {
    float4x4 light_from_world;
    float4 falloff_intensity;
    float4 volume_enabled_pad;
};


struct VoxelProbeGiSettings {
    float4 origin_enabled;
    float4 inv_cell;
    float4 bounds_strength;
};

struct StaticPbrLighting {
    float3 diffuse_factor;
    float3 specular;
    float3 ibl_radiance;
};

struct ShadowSettings {
    float4x4 view_proj[4];
    float4 split_depths;
    float4 light_direction_enabled;
    float4 params;
    float4 camera_forward;
    float4 cascade_texel_sizes;
    float4 bevy_params;
    uint4 dynamic_coverage[4];
};

struct SurfaceFogSettings {
    float4 color_depth;
    float4 flags;
};

struct LocalFogVolume {
    float4 mins;
    float4 maxs;
    float4 color_depth;
};

struct LegacyFogControl {
    float4 values;
    uint4 local_fog_count;
    LocalFogVolume local_fogs[16];
};

struct OceanRenderSettings {
    float4 map_scales[3];
    float4 water_color;
    float4 foam_color;
    float4 ocean_info;
    float4 surface;
    float4 clipmap;
    float4 sun_direction_intensity;
    float4 sun_color;
    float4 sky_ambient;
    float4 spray_info;
    float4 spray_bounds[8];
    float4 spray_planes[8];
    float4 swell;
    float4 swell_motion;
    float4 wind_motion;
    float4 authored_bounds;
    float4 authored_plane;
    float4 mask_ranges[8];
    float4 mask_bounds[8];
    uint4 mask_tiles[8];
    float4 mask_triangles[512];
    float4 sky_segments[16];
    float4 appearance_a;
    float4 appearance_b;
    float4 appearance_c;
    float4 hybrid_eye;
    float4 native_frames[10];
    float4 native_clipmap;
    float4 native_detail;
    uint4 mask_fine_tiles[128];
};

struct SkyFogRegion {
    float4 bounds;
    float4 plane;
    float4 segments[16];
};

struct OceanOptics {
    float4x4 inverse_view_projection;
    float4 eye;
    float4 forward;
    float4 fog;
    float4 params;
    float4 minimum[8];
    float4 maximum[8];
    SkyFogRegion sky_regions[8];
    float4 sky_info;
};

struct OceanInteractionDomain {
    float4 region;
    float4 bounds;
    float4 controls;
    float4 identity;
};

struct OceanInteractionDomains {
    OceanInteractionDomain domains[4];
};

struct CoastalParams {
    float4 grid;
    uint4 control;
    float4 limits;
};

struct CoastalPresentation {
    float4 previous;
    float4 current;
    float4 slopes;
    float4 accounting;
};

struct CoastalSample {
    float4 field;
    float2 slope;
};

struct VertexIn {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] float2 lightmap_uv : TEXCOORD2;
    [[vk::location(5)]] float3 normal : TEXCOORD5;
    [[vk::location(3)]] float4 color : TEXCOORD3;
    [[vk::location(4)]] float static_ao : TEXCOORD4;
};

struct VertexOut {
    [[vk::invariant]] precise float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 lightmap_uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float4 sky_dir_ao : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
    [[vk::location(8)]] float ocean_wave_height : TEXCOORD8;
    [[vk::location(9)]] float2 ocean_uv_m : TEXCOORD9;
    [[vk::location(10)]] nointerpolation float ocean_vertex : TEXCOORD10;
    [[vk::location(11)]] float4 pbr_lightgrid_direction : TEXCOORD11;
    [[vk::location(12)]] float4 pbr_lightgrid_lighting : TEXCOORD12;
    [[vk::location(13)]] float3 vertex_dlight : TEXCOORD13;
    [[vk::location(14)]] nointerpolation uint legacy_dlight_bits : TEXCOORD14;
    [[vk::location(15)]] nointerpolation float4 baked_sun_fit : TEXCOORD15;
};

struct AdditiveVertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 additive_uv1 : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] centroid float2 additive_uv2 : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
    [[vk::location(8)]] centroid float2 lightmap_uv : TEXCOORD8;
};

struct VertexLightgridSample {
    float4 direction;
    float4 lighting;
};

struct RasterGlassTriangle {
    float4 a;
    float4 b;
    float4 c;
    float4 color_a;
    float4 color_b;
    float4 color_c;
};

struct RasterGlassSlot {
    uint4 header;
    RasterGlassTriangle triangles[64];
};

struct LegacyDynamicLighting {
    float3 diffuse_factor;
    float3 wet_specular;
};

struct PbrMaterialSample {
    float roughness;
    float metallic;
    float ao;
    float3 dielectric_f0;
    float specular_scale;
};

struct PbrSurface {
    float3 geometric_n;
    float3 n;
    float3 specular_n;
    float3 v;
    float roughness;
    float metallic;
    float ao;
    float3 f0;
    float3 baked_f0;
};

struct BevyIrradianceVolumeSample {
    float3 irradiance;
    float weight;
};

struct WeatherSurfaceSettings {
    float4 amount_distance;
    float4 puddle;
    float4 occlusion_uv;
    uint4 occlusion_size;
    float4 look;
    float4 film_fade;
    float4 sun_direction;
    float4 sun_radiance;
    float4 wind;
    float4 wake_info;
    float4 wake_a[24];
    float4 wake_b[24];
};

struct WeatherField {
    float exposure;
    float flat_area;
    float basin;
};

struct WeatherPuddle {
    float coverage;
    float depth;
    float damp;
};

struct WeatherSurfaceResponse {
    float wetness;
    float puddle;
    float depth;
    float rim;
    float runoff;
    float runoff_tilt;
    float3 water_normal;
};

struct WeatherCoatEnvironment {
    float3 radiance;
    float3 probe;
    float3 sky;
    float sky_share;
};

struct LegacyStampGpu {
    float4 position_half_width;
    float4 forward_half_length;
    float4 normal_depth;
    uint4 foot_kind;
};

struct SurfaceDeformationUniform {
    uint4 header;
    uint4 snowflow_header;
    float4 snowflow_params;
    float4 snowflow_params2;
    float4 legacy_bounds;
    LegacyStampGpu stamps[32];
};

struct NinjaSnowShading {
    float3 color_scale;
    float3 normal;
    float roughness;
};

struct VanillaWakePlanes {
    float4 info;
    float4 planes[8];
};

NinjaSnowShading djk_make_NinjaSnowShading(float3 v_color_scale, float3 v_normal, float v_roughness) { NinjaSnowShading r = (NinjaSnowShading)0; r.color_scale = v_color_scale; r.normal = v_normal; r.roughness = v_roughness; return r; }

[[vk::binding(0, 5)]] Texture2D<float4> ocean_scene : register(t0, space5);

[[vk::binding(1, 5)]] SamplerState ocean_scene_sampler : register(s1, space5);

[[vk::binding(2, 5)]] Texture2D<float4> ocean_scene_depth : register(t2, space5);

[[vk::binding(3, 5)]] ConstantBuffer<OceanOptics> ocean_optics : register(b3, space5);

static const uint CLUSTER_X = 16u;

static const uint CLUSTER_Y = 9u;

static const uint CLUSTER_Z = 24u;

static const float CLUSTER_NEAR = 1.0;

static const float CLUSTER_FAR = 65536.0;

static const float LOCAL_SHADOW_NEAR = 4.0;

static const uint CLASSIC_FULLBRIGHT = 1u;

static const uint CLASSIC_VERTEX_LIGHT = 2u;

static const uint CLASSIC_LIGHTMAP_ONLY = 4u;

#ifndef DJK_ENABLE_PBR
#define DJK_ENABLE_PBR false
#endif
static const bool ENABLE_PBR = DJK_ENABLE_PBR;

#ifndef DJK_ENABLE_POM
#define DJK_ENABLE_POM false
#endif
static const bool ENABLE_POM = DJK_ENABLE_POM;

#ifndef DJK_ENABLE_POINT_LIGHTS
#define DJK_ENABLE_POINT_LIGHTS false
#endif
static const bool ENABLE_POINT_LIGHTS = DJK_ENABLE_POINT_LIGHTS;

#ifndef DJK_ENABLE_MAP_LIGHT_SIMULATION
#define DJK_ENABLE_MAP_LIGHT_SIMULATION false
#endif
static const bool ENABLE_MAP_LIGHT_SIMULATION = DJK_ENABLE_MAP_LIGHT_SIMULATION;

#ifndef DJK_ENABLE_SOURCE_MAP_WORLD
#define DJK_ENABLE_SOURCE_MAP_WORLD false
#endif
static const bool ENABLE_SOURCE_MAP_WORLD = DJK_ENABLE_SOURCE_MAP_WORLD;

#ifndef DJK_ENABLE_LEGACY_DLIGHTS
#define DJK_ENABLE_LEGACY_DLIGHTS false
#endif
static const bool ENABLE_LEGACY_DLIGHTS = DJK_ENABLE_LEGACY_DLIGHTS;

#ifndef DJK_ENABLE_VERTEX_DLIGHTS
#define DJK_ENABLE_VERTEX_DLIGHTS false
#endif
static const bool ENABLE_VERTEX_DLIGHTS = DJK_ENABLE_VERTEX_DLIGHTS;


#ifndef DJK_ENABLE_AREA_LIGHTS
#define DJK_ENABLE_AREA_LIGHTS false
#endif
static const bool ENABLE_AREA_LIGHTS = DJK_ENABLE_AREA_LIGHTS;

#ifndef DJK_ENABLE_VOXEL_GI
#define DJK_ENABLE_VOXEL_GI false
#endif
static const bool ENABLE_VOXEL_GI = DJK_ENABLE_VOXEL_GI;
#ifndef DJK_ENABLE_CACHED_WORLD_GI
#define DJK_ENABLE_CACHED_WORLD_GI false
#endif
static const bool ENABLE_CACHED_WORLD_GI = DJK_ENABLE_CACHED_WORLD_GI;

#ifndef DJK_ENABLE_IRRADIANCE_VOLUME
#define DJK_ENABLE_IRRADIANCE_VOLUME false
#endif
static const bool ENABLE_IRRADIANCE_VOLUME = DJK_ENABLE_IRRADIANCE_VOLUME;

#ifndef DJK_ENABLE_LOCAL_SHADOWS
#define DJK_ENABLE_LOCAL_SHADOWS false
#endif
static const bool ENABLE_LOCAL_SHADOWS = DJK_ENABLE_LOCAL_SHADOWS;

#ifndef DJK_ENABLE_CASCADED_SHADOWS
#define DJK_ENABLE_CASCADED_SHADOWS false
#endif
static const bool ENABLE_CASCADED_SHADOWS = DJK_ENABLE_CASCADED_SHADOWS;

#ifndef DJK_ENABLE_PLANAR_REFLECTIONS
#define DJK_ENABLE_PLANAR_REFLECTIONS false
#endif
static const bool ENABLE_PLANAR_REFLECTIONS = DJK_ENABLE_PLANAR_REFLECTIONS;

#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG false
#endif
static const bool ENABLE_LEGACY_FOG = DJK_ENABLE_LEGACY_FOG;

#ifndef DJK_ENABLE_JUMP_SHADE
#define DJK_ENABLE_JUMP_SHADE false
#endif
static const bool ENABLE_JUMP_SHADE = DJK_ENABLE_JUMP_SHADE;

#ifndef DJK_ENABLE_CLASSIC_RENDER_FLAGS
#define DJK_ENABLE_CLASSIC_RENDER_FLAGS true
#endif
static const bool ENABLE_CLASSIC_RENDER_FLAGS = DJK_ENABLE_CLASSIC_RENDER_FLAGS;

#ifndef DJK_ENABLE_BAKED_SUN_RELIGHT
#define DJK_ENABLE_BAKED_SUN_RELIGHT false
#endif
static const bool ENABLE_BAKED_SUN_RELIGHT = DJK_ENABLE_BAKED_SUN_RELIGHT;

#ifndef DJK_ENABLE_STATIC_BSP_AO
#define DJK_ENABLE_STATIC_BSP_AO true
#endif
static const bool ENABLE_STATIC_BSP_AO = DJK_ENABLE_STATIC_BSP_AO;

#ifndef DJK_ENABLE_STATIC_BSP_AO_ATLAS
#define DJK_ENABLE_STATIC_BSP_AO_ATLAS false
#endif
static const bool ENABLE_STATIC_BSP_AO_ATLAS = DJK_ENABLE_STATIC_BSP_AO_ATLAS;

#ifndef DJK_ENABLE_DELUXE
#define DJK_ENABLE_DELUXE true
#endif
static const bool ENABLE_DELUXE = DJK_ENABLE_DELUXE;

#ifndef DJK_ENABLE_DELUXE_SPECULAR
#define DJK_ENABLE_DELUXE_SPECULAR true
#endif
static const bool ENABLE_DELUXE_SPECULAR = DJK_ENABLE_DELUXE_SPECULAR;

#ifndef DJK_ENABLE_PLANAR_DEBUG
#define DJK_ENABLE_PLANAR_DEBUG true
#endif
static const bool ENABLE_PLANAR_DEBUG = DJK_ENABLE_PLANAR_DEBUG;

#ifndef DJK_ENABLE_DETAIL_TEXTURES
#define DJK_ENABLE_DETAIL_TEXTURES false
#endif
static const bool ENABLE_DETAIL_TEXTURES = DJK_ENABLE_DETAIL_TEXTURES;

#ifndef DJK_ENABLE_DYNAMIC_LIGHT_DEBUG
#define DJK_ENABLE_DYNAMIC_LIGHT_DEBUG true
#endif
static const bool ENABLE_DYNAMIC_LIGHT_DEBUG = DJK_ENABLE_DYNAMIC_LIGHT_DEBUG;

#ifndef DJK_ENABLE_SURFACE_DEFORMATION
#define DJK_ENABLE_SURFACE_DEFORMATION true
#endif
static const bool ENABLE_SURFACE_DEFORMATION = DJK_ENABLE_SURFACE_DEFORMATION;

#ifndef DJK_ENABLE_ALPHA_TEST
#define DJK_ENABLE_ALPHA_TEST true
#endif
static const bool ENABLE_ALPHA_TEST = DJK_ENABLE_ALPHA_TEST;

#ifndef DJK_MATERIAL_KEY_FLAGS
#define DJK_MATERIAL_KEY_FLAGS 0u
#endif
static const uint MATERIAL_KEY_FLAGS = DJK_MATERIAL_KEY_FLAGS;

#ifndef DJK_MATERIAL_KEY_FLAGS_MASK
#define DJK_MATERIAL_KEY_FLAGS_MASK 0u
#endif
static const uint MATERIAL_KEY_FLAGS_MASK = DJK_MATERIAL_KEY_FLAGS_MASK;

#ifndef DJK_MATERIAL_KEY_FLAGS_W
#define DJK_MATERIAL_KEY_FLAGS_W 0u
#endif
static const uint MATERIAL_KEY_FLAGS_W = DJK_MATERIAL_KEY_FLAGS_W;

#ifndef DJK_MATERIAL_KEY_FLAGS_W_MASK
#define DJK_MATERIAL_KEY_FLAGS_W_MASK 0u
#endif
static const uint MATERIAL_KEY_FLAGS_W_MASK = DJK_MATERIAL_KEY_FLAGS_W_MASK;

#ifndef DJK_MATERIAL_KEY_TC_GEN
#define DJK_MATERIAL_KEY_TC_GEN 4294967295u
#endif
static const uint MATERIAL_KEY_TC_GEN = DJK_MATERIAL_KEY_TC_GEN;

#ifndef DJK_MATERIAL_KEY_ALPHA_FUNC
#define DJK_MATERIAL_KEY_ALPHA_FUNC 0u
#endif
static const uint MATERIAL_KEY_ALPHA_FUNC = DJK_MATERIAL_KEY_ALPHA_FUNC;

#ifndef DJK_PBR_SHARED_MATERIAL_EVAL
#define DJK_PBR_SHARED_MATERIAL_EVAL true
#endif
static const bool PBR_SHARED_MATERIAL_EVAL = DJK_PBR_SHARED_MATERIAL_EVAL;

#ifndef DJK_PBR_SHARED_TANGENT_FRAME
#define DJK_PBR_SHARED_TANGENT_FRAME true
#endif
static const bool PBR_SHARED_TANGENT_FRAME = DJK_PBR_SHARED_TANGENT_FRAME;

#ifndef DJK_POM_MIP_AWARE
#define DJK_POM_MIP_AWARE true
#endif
static const bool POM_MIP_AWARE = DJK_POM_MIP_AWARE;

#ifndef DJK_POM_ADAPTIVE_STEPS
#define DJK_POM_ADAPTIVE_STEPS false
#endif
static const bool POM_ADAPTIVE_STEPS = DJK_POM_ADAPTIVE_STEPS;

#ifndef DJK_PBR_COMPANION_SAMPLER
#define DJK_PBR_COMPANION_SAMPLER false
#endif
static const bool PBR_COMPANION_SAMPLER = DJK_PBR_COMPANION_SAMPLER;

#ifndef DJK_PBR_VERTEX_LIGHTGRID
#define DJK_PBR_VERTEX_LIGHTGRID false
#endif
static const bool PBR_VERTEX_LIGHTGRID = DJK_PBR_VERTEX_LIGHTGRID;

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);

[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);

[[vk::binding(34, 1)]] Texture2DArray<float4> baked_local_texture : register(t34, space1);
[[vk::binding(37, 1)]] Texture2DArray<float4> gi_atlas_texture : register(t37, space1);

[[vk::binding(35, 1)]] Texture2D<float4> static_sun_aux : register(t35, space1);
[[vk::binding(38, 1)]] Texture2D<float4> static_sun_detail : register(t38, space1);

[[vk::binding(2, 1)]] Texture2D<float4> lightmap_texture : register(t2, space1);

[[vk::binding(3, 1)]] SamplerState lightmap_sampler : register(s3, space1);

[[vk::binding(4, 1)]] ConstantBuffer<Material> material : register(b4, space1);

[[vk::binding(5, 1)]] Texture2D<float4> sky_rt : register(t5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> sky_bk : register(t6, space1);

[[vk::binding(7, 1)]] Texture2D<float4> sky_lf : register(t7, space1);

[[vk::binding(8, 1)]] Texture2D<float4> sky_ft : register(t8, space1);

[[vk::binding(9, 1)]] Texture2D<float4> sky_up : register(t9, space1);

[[vk::binding(10, 1)]] Texture2D<float4> sky_dn : register(t10, space1);

[[vk::binding(11, 1)]] SamplerState sky_sampler : register(s11, space1);

[[vk::binding(32, 1)]] ConstantBuffer<Material> additive_stage1 : register(b32, space1);

[[vk::binding(33, 1)]] ConstantBuffer<Material> additive_stage2 : register(b33, space1);

[[vk::binding(24, 1)]] SamplerState additive_clamp_sampler : register(s24, space1);

[[vk::binding(12, 1)]] Texture2D<float4> normal_texture : register(t12, space1);

[[vk::binding(13, 1)]] Texture2D<float4> roughness_texture : register(t13, space1);

[[vk::binding(14, 1)]] Texture2D<float4> height_texture : register(t14, space1);

[[vk::binding(15, 1)]] ConstantBuffer<SurfaceFogSettings> surface_fog : register(b15, space1);

[[vk::binding(16, 1)]] Texture2D<float4> metallic_texture : register(t16, space1);

[[vk::binding(17, 1)]] Texture2D<float4> specular_texture : register(t17, space1);

[[vk::binding(18, 1)]] Texture2D<float4> emissive_texture : register(t18, space1);

[[vk::binding(19, 1)]] TextureCube<float4> reflection_probe_texture : register(t19, space1);

[[vk::binding(20, 1)]] SamplerState reflection_probe_sampler : register(s20, space1);

[[vk::binding(36, 1)]] Texture2D<float4> environment_brdf : register(t36, space1);

[[vk::binding(28, 1)]] SamplerState pbr_sampler : register(s28, space1);

[[vk::binding(29, 1)]] Texture2D<float4> deluxemap_texture : register(t29, space1);

[[vk::binding(30, 1)]] Texture2D<float4> detail_texture : register(t30, space1);

[[vk::binding(31, 1)]] SamplerState detail_sampler : register(s31, space1);

[[vk::binding(0, 2)]] StructuredBuffer<PointLight> dynamic_lights : register(t0, space2);

uint djk_length_dynamic_lights() { uint n, stride; dynamic_lights.GetDimensions(n,stride); return n; }

[[vk::binding(1, 2)]] StructuredBuffer<ClusterRecord> light_clusters : register(t1, space2);

uint djk_length_light_clusters() { uint n, stride; light_clusters.GetDimensions(n,stride); return n; }

[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings : register(b2, space2);

[[vk::binding(3, 2)]] ConstantBuffer<PbrSettings> pbr_settings : register(b3, space2);

[[vk::binding(4, 2)]] TextureCubeArray<float> local_shadow_texture : register(t4, space2);

[[vk::binding(5, 2)]] SamplerComparisonState local_shadow_sampler : register(s5, space2);

[[vk::binding(6, 2)]] Texture3D<float4> static_lightgrid_direction : register(t6, space2);

[[vk::binding(8, 2)]] SamplerState static_lightgrid_sampler : register(s8, space2);

[[vk::binding(9, 2)]] ConstantBuffer<StaticLightGridSettings> static_lightgrid : register(b9, space2);

[[vk::binding(10, 2)]] Texture3D<float4> voxel_gi_point : register(t10, space2);

[[vk::binding(11, 2)]] Texture3D<float4> voxel_gi_area : register(t11, space2);

[[vk::binding(12, 2)]] ConstantBuffer<VoxelProbeGiSettings> voxel_gi : register(b12, space2);

[[vk::binding(13, 2)]] Texture3D<float4> irradiance_volume : register(t13, space2);

[[vk::binding(14, 2)]] ConstantBuffer<IrradianceVolumeSettings> irradiance_volume_info : register(b14, space2);

[[vk::binding(16, 2)]] StructuredBuffer<uint> legacy_dlight_surface_masks : register(t16, space2);

uint djk_length_legacy_dlight_surface_masks() { uint n, stride; legacy_dlight_surface_masks.GetDimensions(n,stride); return n; }

[[vk::binding(18, 2)]] StructuredBuffer<float2> static_ao_atlas_uv : register(t18, space2);

uint djk_length_static_ao_atlas_uv() { uint n, stride; static_ao_atlas_uv.GetDimensions(n,stride); return n; }

[[vk::binding(19, 2)]] Texture2D<float4> static_ao_atlas : register(t19, space2);
[[vk::binding(20, 2)]] Texture2DArray<float4> cached_world_atlas : register(t20, space2);
[[vk::binding(21, 2)]] StructuredBuffer<uint> cached_world_gi : register(t21, space2);
uint4 cached_world_grid() {
    return uint4(cached_world_gi[0],cached_world_gi[1],cached_world_gi[2],cached_world_gi[3]);
}
float2 cached_world_uv(float2 uv) {
    let grid=cached_world_grid(); let page=material.wave_funcs.w;
    if (grid.x==0u || page==0u || page>grid.w) return float2(-1.0);
    let record=page*4u;
    let size=uint2(cached_world_gi[record],cached_world_gi[record+1u]);
    let p=min(uint2(clamp(uv,float2(0.0),float2(1.0))*float2(size)),size-1u);
    let chart=cached_world_gi[cached_world_gi[record+2u]+p.y*size.x+p.x];
    if (chart==0u) return float2(-1.0);
    let t=asfloat(uint4(cached_world_gi[chart],cached_world_gi[chart+1u],cached_world_gi[chart+2u],cached_world_gi[chart+3u]));
    return uv*t.xy+t.zw;
}

[[vk::binding(0, 3)]] Texture2DArray<float> shadow_texture : register(t0, space3);

[[vk::binding(1, 3)]] SamplerComparisonState shadow_sampler : register(s1, space3);

[[vk::binding(2, 3)]] ConstantBuffer<ShadowSettings> shadow_settings : register(b2, space3);

[[vk::binding(3, 3)]] ConstantBuffer<LegacyFogControl> legacy_fog : register(b3, space3);

[[vk::binding(4, 3)]] Texture2D<float4> weather_occlusion_height : register(t4, space3);

[[vk::binding(5, 3)]] ConstantBuffer<WeatherSurfaceSettings> weather_surface : register(b5, space3);

[[vk::binding(7, 3)]] Texture2DArray<float> sky_admission_texture : register(t7, space3);

[[vk::binding(0, 4)]] Texture2DArray<float4> planar_reflection_texture : register(t0, space4);

[[vk::binding(1, 4)]] SamplerState planar_reflection_sampler : register(s1, space4);

[[vk::binding(2, 4)]] ConstantBuffer<PlanarReflectionSettings> planar_reflection : register(b2, space4);

[[vk::binding(0, 6)]] Texture2DArray<float4> ocean_displacement : register(t0, space6);

[[vk::binding(12, 6)]] Texture2DArray<float4> ocean_displacement_medium : register(t12, space6);

[[vk::binding(13, 6)]] Texture2DArray<float4> ocean_displacement_far : register(t13, space6);

[[vk::binding(1, 6)]] Texture2DArray<float4> ocean_normal : register(t1, space6);

[[vk::binding(2, 6)]] SamplerState ocean_sampler : register(s2, space6);

[[vk::binding(3, 6)]] ConstantBuffer<OceanRenderSettings> ocean : register(b3, space6);

[[vk::binding(5, 6)]] StructuredBuffer<float> ocean_windrow : register(t5, space6);

uint djk_length_ocean_windrow() { uint n, stride; ocean_windrow.GetDimensions(n,stride); return n; }

[[vk::binding(14, 6)]] StructuredBuffer<float> ocean_windrow_medium : register(t14, space6);

uint djk_length_ocean_windrow_medium() { uint n, stride; ocean_windrow_medium.GetDimensions(n,stride); return n; }

[[vk::binding(15, 6)]] StructuredBuffer<float> ocean_windrow_far : register(t15, space6);

uint djk_length_ocean_windrow_far() { uint n, stride; ocean_windrow_far.GetDimensions(n,stride); return n; }

[[vk::binding(6, 6)]] Texture2DArray<float4> ocean_interaction_field : register(t6, space6);

[[vk::binding(7, 6)]] ConstantBuffer<OceanInteractionDomains> ocean_interaction : register(b7, space6);

[[vk::binding(9, 6)]] ConstantBuffer<CoastalParams> coastal_params : register(b9, space6);

[[vk::binding(10, 6)]] StructuredBuffer<int4> coastal_lookup : register(t10, space6);

uint djk_length_coastal_lookup() { uint n, stride; coastal_lookup.GetDimensions(n,stride); return n; }

[[vk::binding(11, 6)]] ByteAddressBuffer coastal_surface : register(t11, space6);

[[vk::binding(17, 2)]] StructuredBuffer<RasterGlassSlot> raster_glass_slots : register(t17, space2);

uint djk_length_raster_glass_slots() { uint n, stride; raster_glass_slots.GetDimensions(n,stride); return n; }

static const float3 RNM_BASIS[3] = {
    float3(0.81649661064147949, 0.0, 0.57735025882720947),
    float3(-0.40824833512306213, 0.70710676908493042, 0.57735025882720947),
    float3(-0.40824821591377258, -0.7071068286895752, 0.57735025882720947),
};

#ifndef DJK_LEGACY_WORLD_ENCODED_BLEND
#define DJK_LEGACY_WORLD_ENCODED_BLEND false
#endif
static const bool LEGACY_WORLD_ENCODED_BLEND = DJK_LEGACY_WORLD_ENCODED_BLEND;

#ifndef DJK_JK2_LEGACY_COLOR
#define DJK_JK2_LEGACY_COLOR false
#endif
static const bool JK2_LEGACY_COLOR = DJK_JK2_LEGACY_COLOR;

static const float WEATHER_NO_COVER = -1.0e19;

static const float WEATHER_PI = 3.14159265359;

static const float WEATHER_SHELTER_GAIN = 2.0;

#ifndef DJK_ENABLE_WEATHER_SURFACE
#define DJK_ENABLE_WEATHER_SURFACE true
#endif
static const bool ENABLE_WEATHER_SURFACE = DJK_ENABLE_WEATHER_SURFACE;

static const float WEATHER_RUNOFF_ACROSS = 11.0;

static const float WEATHER_RUNOFF_ALONG = 260.0;

static const float WEATHER_RUNOFF_SPEED = 55.0;

static const float WEATHER_RUNOFF_TILT = 0.45;

static const float WEATHER_RUNOFF_FINE = 3.1;

static const float WEATHER_RUNOFF_FINE_ALONG = 58.0;

static const float WEATHER_RUNOFF_FINE_SPEED = 4.5;

static const float WEATHER_RUNOFF_FINE_GAIN = 0.45;

static const float WEATHER_RUNOFF_SAMPLE = 0.35;

static const uint MATERIAL_FLAG_RGB_VERTEX = 0x00000001u;

static const uint MATERIAL_FLAG_IMPLICIT_LIGHTMAP = 0x00000002u;

static const uint MATERIAL_FLAG_DYNAMIC_RECEIVER = 0x00000004u;

static const uint MATERIAL_FLAG_NORMAL_MAP = 0x00000008u;

static const uint MATERIAL_FLAG_ROUGHNESS_MAP = 0x00000010u;

static const uint MATERIAL_FLAG_HEIGHT_MAP = 0x00000020u;

static const uint MATERIAL_FLAG_METALLIC_MAP = 0x00000040u;

static const uint MATERIAL_FLAG_SPECULAR_MAP = 0x00000080u;

static const uint MATERIAL_FLAG_EMISSIVE_MAP = 0x00000100u;

static const uint MATERIAL_FLAG_PACKED_RMO = 0x00000200u;

static const uint MATERIAL_FLAG_HEIGHT_FROM_ALPHA = 0x00000400u;

static const uint MATERIAL_FLAG_REFLECTION_PROBE = 0x00000800u;

static const uint MATERIAL_FLAG_PLANAR_REFLECTION = 0x00001000u;

static const uint MATERIAL_FLAG_PLANAR_DEBUG = 0x00004000u;

static const uint MATERIAL_FLAG_BLENDED_ENVIRONMENT = 0x00008000u;

static const uint MATERIAL_FLAG_VERTEX_LIT = 0x00020000u;

static const uint MATERIAL_FLAG_RMO_SPECULAR_ALPHA = 0x00040000u;

static const uint MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX = 0x00080000u;

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

static const uint MATERIAL_FLAG_EXPLICIT_LIGHTMAP = 0x00800000u;

static const uint MATERIAL_FLAG_HAS_LIGHTMAP = 0x01000000u;

static const uint MATERIAL_FLAG_OPAQUE_STAGE = 0x02000000u;

static const uint MATERIAL_FLAG_RGB_WAVE = 0x08000000u;

static const uint MATERIAL_FLAG_ALPHA_WAVE = 0x10000000u;

static const uint MATERIAL_FLAG_LEGACY_SRGB = 0x20000000u;

static const uint MATERIAL_FLAG_MASK_TEXTURE_ALPHA = 0x40000000u;

static const uint MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE = 0x80000000u;

static const uint MATERIAL_FLAG_DETAIL = 0x00000002u;

static const uint MATERIAL_FLAG_AUTHORED_ENVIRONMENT = 0x00000004u;

static const uint MATERIAL_FLAG_PLANAR_SRC_ALPHA = 0x00000040u;

static const uint MATERIAL_FLAG_PLANAR_ONE_MINUS_SRC_ALPHA = 0x00000080u;

static const uint MATERIAL_SURFACE_KIND_MASK = 0x00001f00u;

static const uint MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP = 0x00010000u;

static const uint MATERIAL_FLAG_GLASS = 0x00020000u;

static const uint MATERIAL_FLAG_FOLIAGE_WIND = 0x00040000u;

static const uint MATERIAL_FLAG_BAKED_ADDITIVE = 0x00080000u;

static const uint MATERIAL_FLAG_SKY_OVERLAY = 0x00100000u;

static const uint MATERIAL_FLAG_ADDITIVE_ONE = 0x00200000u;

static const uint MATERIAL_FLAG_VERTEX_OVERLAY = 0x00400000u;

static const uint MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION = 0x00800000u;

static const uint MATERIAL_FLAG_ADDITIVE_CLAMP = 0x01000000u;

static const uint MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE = 0x02000000u;

static const uint MATERIAL_FLAG_VANILLA_WATER_WAKE = 0x04000000u;

static const uint MATERIAL_FLAG_LEGACY_CONSTANT_TINT = 0x08000000u;

static const uint MATERIAL_FLAG_ENCODED_MODULATION = 0x10000000u;

static const uint MATERIAL_FLAG_WORLD_SPECULAR_ALPHA = 0x20000000u;

static const uint MATERIAL_SURFACE_KIND_SHIFT = 8u;

[[vk::binding(1, 0)]] Texture2D<float4> foliage_wind_noise : register(t1, space0);

[[vk::binding(2, 0)]] SamplerState foliage_wind_sampler : register(s2, space0);

static const uint MAX_SURFACE_DEFORMATION_STAMPS = 32u;

static const uint FOOTPRINT_MODE_2D = 1u;

static const uint FOOTPRINT_MODE_3D = 2u;

static const uint FOOTPRINT_MODE_NINJA = 3u;

static const uint FOOTPRINT_MODE_NINJA_COMPOSITE = 4u;

static const uint MATERIAL_SNOW_WORD = 14u;

static const float JKA_MARK_RADIUS = 6.0;

[[vk::binding(21, 1)]] ConstantBuffer<SurfaceDeformationUniform> surface_deformation : register(b21, space1);

[[vk::binding(22, 1)]] Texture2D<float4> stock_footstep_l : register(t22, space1);

[[vk::binding(23, 1)]] Texture2D<float4> stock_footstep_r : register(t23, space1);

#define stock_footstep_sampler additive_clamp_sampler

[[vk::binding(25, 1)]] Texture2D<float4> snowflow_field_0 : register(t25, space1);

[[vk::binding(26, 1)]] Texture2D<float4> snowflow_field_1 : register(t26, space1);

[[vk::binding(27, 1)]] SamplerState snowflow_field_sampler : register(s27, space1);

[[vk::binding(3, 0)]] Texture2DArray<float4> vanilla_wake_atlas : register(t3, space0);

[[vk::binding(4, 0)]] ConstantBuffer<VanillaWakePlanes> vanilla_wake_planes : register(b4, space0);


CoastalPresentation djk_coastal_record(uint k) { uint at = 16u + k*64u; CoastalPresentation r; r.previous=asfloat(coastal_surface.Load4(at)); r.current=asfloat(coastal_surface.Load4(at+16u)); r.slopes=asfloat(coastal_surface.Load4(at+32u)); r.accounting=asfloat(coastal_surface.Load4(at+48u)); return r; }

Material djk_value_material() { Material m; m.header = material.header; m.vector_s = material.vector_s; m.vector_t = material.vector_t; m.mods[0] = material.mods[0]; m.mods[1] = material.mods[1]; m.mods[2] = material.mods[2]; m.mods[3] = material.mods[3]; m.mods[4] = material.mods[4]; m.mods[5] = material.mods[5]; m.mods[6] = material.mods[6]; m.mods[7] = material.mods[7]; m.color = material.color; m.params = material.params; m.pbr_params0 = material.pbr_params0; m.pbr_params1 = material.pbr_params1; m.reflection_probe = material.reflection_probe; m.planar_plane = material.planar_plane; m.wave_rgb = material.wave_rgb; m.wave_alpha = material.wave_alpha; m.wave_funcs = material.wave_funcs; m.ocean_color = material.ocean_color; m.ocean_material = material.ocean_material; m.ocean_waves = material.ocean_waves; m.ocean_blend_color = material.ocean_blend_color; m.deform_move_vector = material.deform_move_vector; m.deform_move_wave = material.deform_move_wave; return m; }

Material djk_value_additive_stage1() { Material m; m.header = additive_stage1.header; m.vector_s = additive_stage1.vector_s; m.vector_t = additive_stage1.vector_t; m.mods[0] = additive_stage1.mods[0]; m.mods[1] = additive_stage1.mods[1]; m.mods[2] = additive_stage1.mods[2]; m.mods[3] = additive_stage1.mods[3]; m.mods[4] = additive_stage1.mods[4]; m.mods[5] = additive_stage1.mods[5]; m.mods[6] = additive_stage1.mods[6]; m.mods[7] = additive_stage1.mods[7]; m.color = additive_stage1.color; m.params = additive_stage1.params; m.pbr_params0 = additive_stage1.pbr_params0; m.pbr_params1 = additive_stage1.pbr_params1; m.reflection_probe = additive_stage1.reflection_probe; m.planar_plane = additive_stage1.planar_plane; m.wave_rgb = additive_stage1.wave_rgb; m.wave_alpha = additive_stage1.wave_alpha; m.wave_funcs = additive_stage1.wave_funcs; m.ocean_color = additive_stage1.ocean_color; m.ocean_material = additive_stage1.ocean_material; m.ocean_waves = additive_stage1.ocean_waves; m.ocean_blend_color = additive_stage1.ocean_blend_color; m.deform_move_vector = additive_stage1.deform_move_vector; m.deform_move_wave = additive_stage1.deform_move_wave; return m; }

Material djk_value_additive_stage2() { Material m; m.header = additive_stage2.header; m.vector_s = additive_stage2.vector_s; m.vector_t = additive_stage2.vector_t; m.mods[0] = additive_stage2.mods[0]; m.mods[1] = additive_stage2.mods[1]; m.mods[2] = additive_stage2.mods[2]; m.mods[3] = additive_stage2.mods[3]; m.mods[4] = additive_stage2.mods[4]; m.mods[5] = additive_stage2.mods[5]; m.mods[6] = additive_stage2.mods[6]; m.mods[7] = additive_stage2.mods[7]; m.color = additive_stage2.color; m.params = additive_stage2.params; m.pbr_params0 = additive_stage2.pbr_params0; m.pbr_params1 = additive_stage2.pbr_params1; m.reflection_probe = additive_stage2.reflection_probe; m.planar_plane = additive_stage2.planar_plane; m.wave_rgb = additive_stage2.wave_rgb; m.wave_alpha = additive_stage2.wave_alpha; m.wave_funcs = additive_stage2.wave_funcs; m.ocean_color = additive_stage2.ocean_color; m.ocean_material = additive_stage2.ocean_material; m.ocean_waves = additive_stage2.ocean_waves; m.ocean_blend_color = additive_stage2.ocean_blend_color; m.deform_move_vector = additive_stage2.deform_move_vector; m.deform_move_wave = additive_stage2.deform_move_wave; return m; }

float tc_stretch_wave(uint kind, float phase);

uint material_flags();

uint material_flags_w();

uint material_tc_gen();

bool material_alpha_rejects(float alpha);

float2 static_ao_vertex_uv(uint vertex_index, uint instance_index);

float static_ao_visibility(float ao, float2 uv);

uint coastal_hash(int2 coordinate);

uint coastal_cell(int2 coordinate);

bool coastal_open_at(int2 coordinate, uint axis);

bool coastal_connected(int2 a, int2 b);

bool ocean_sky_exterior(float2 position);

CoastalSample sample_coastal(float3 position);

float4 sample_ocean_interaction(float3 position);

float world_specular_alpha(float3 position, float3 normal, float3 viewer);

float wave_noise(float t);

float wave_value(uint func, float4 p, float time);

float rgb_wave_glow(uint func, float4 p, float time);

bool jk2_encoded_wave();

float rgb_wave_color(uint func, float4 p, float time);

float shader_stage_time();

float4 apply_wave_gens(float4 color);

float2 apply_tc_mods(float2 base_uv, float3 world_pos);

float2 generated_uv(VertexIn input);

bool is_ocean_vertex(VertexIn input);

float2 ocean_clipmap_center(VertexIn input);

float3 ocean_clipmap_position(VertexIn input);

bool ocean_mask_contains(int slot, float2 p);

float promoted_ocean_edge_weight(float3 position, float2 mesh_center);

float4 sample_ocean_displacement(float3 position, bool is_ocean, float2 mesh_center);

float3 pbr_lightgrid_uvw(float3 position, float3 origin, float3 inverse_size, float3 bounds);

float3 pbr_lightgrid_direction(float3 encoded, float3 geometric_normal);

VertexLightgridSample sample_vertex_static_lightgrid(float3 world_position, float3 geometric_normal);

float q3map_effective_distance(PointLight light, float distance_to_light);

float q3map_surface_angle(PointLight light, float ndotl);

float local_light_attenuation(PointLight light, float distance_to_light);

float q3map_light_scalar(PointLight light, float distance_to_light, float surface_angle);

bool q3map_fast_contribution_visible(float light_scalar);

float local_light_surface_scale(PointLight light);

float3 transient_vertex_dlight(float3 world_position, float3 world_normal);

float4 baked_additive_vertex_gain(float4 color, float packed_rgb);

VertexOut world_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id);

VertexIn autosprite_input(VertexIn original);

float3 billboard_oct_decode(float2 e);

VertexIn autosprite2_input(VertexIn original);

VertexIn moved_shader_input(VertexIn original);

float3 material_gi_vertex_coord(uint index, uint instance);

float3x3 geometric_frame(VertexOut input);

float3x3 cotangent_frame(VertexOut input);

float4 companion_sample_height(float2 uv, float2 uv_dx, float2 uv_dy);

float4 companion_sample_normal(float2 uv);

float2 parallax_uv(VertexOut input, float3x3 shared_frame);

float3 cotangent_normal(VertexOut input, float2 uv, float3x3 shared_frame);

float sample_shadow_map_bevy_hardware(float2 light_local, float depth, int cascade);

float sample_shadow_map_bevy_castano(float2 light_local, float depth, int cascade);

float sample_cascade_shadow_legacy(VertexOut input, float3 normal, int cascade);

float sample_cascade_shadow_bevy(VertexOut input, float3 normal, int cascade);

float shader_sun_sky_admission(VertexOut input, int cascade);

float cascaded_shadow_visibility(VertexOut input, float3 normal);

ClusterRecord cluster_for_fragment(VertexOut input);

float sample_local_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal);

float local_light_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal);

bool baked_local_moving_maybe(PointLight light, float3 position);

float baked_local_moving_visibility(PointLight light, float3 position, float3 normal);

float3 raster_glass_throughput(PointLight light, float3 receiver);

float3 raster_sun_glass_throughput(float3 receiver, float3 normal);

float3 sun_shadow_transmission(VertexOut input, float3 normal);

float3 local_light_shadow_rgb(PointLight light, float3 world_position, float3 receiver_normal);

float emitter_visibility(PointLight light, float3 direction_to_light);

bool quad_light(PointLight light);

float3 quad_light_basis_x(float3 n);

float3 quad_light_basis_y(float3 n);

float3 quad_light_edge(float3 v1, float3 v2);

float3 quad_light_horizon(float3 a, float3 b, float3 n);

float3 quad_light_clipped_edge(float3 a, float3 b, float3 n);

float quad_light_form_factor(PointLight light, float3 p, float3 n);

float quad_light_radiance(PointLight light, float distance_to_light);

bool direct_light_source_enabled(PointLight light);

bool dynamic_light_debug_enabled();

float3 runtime_dynamic_light_debug(VertexOut input);

LegacyDynamicLighting legacy_dynamic_light(VertexOut input);

float openjk_dlight_fallback_texel(int2 coord);

float sample_openjk_dlight_fallback(float2 uv);

float3 openjk_projected_dlight_contribution(VertexOut input);

LegacyDynamicLighting clustered_dynamic_light_legacy(VertexOut input, WeatherSurfaceResponse weather);

float distribution_ggx(float3 n, float3 h, float roughness);

float geometry_schlick_ggx(float ndotv, float roughness);

float geometry_smith(float3 n, float3 v, float3 l, float roughness);

float3 fresnel_schlick(float cos_theta, float3 f0);

float4 companion_sample_roughness(float2 uv);

float4 companion_sample_metallic(float2 uv);

float4 companion_sample_specular(float2 uv);

PbrMaterialSample sample_pbr_material(float2 uv);

PbrSurface default_pbr_surface(VertexOut input, float3 albedo, WeatherSurfaceResponse weather);

PbrSurface evaluate_pbr_surface(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame);

PbrSurface pbr_surface_for_path(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface);

float3 reflection_probe_specular(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface, float3 lighting);

float3 rend2_baked_color(float3 albedo, float3 illumination, float3 diffuse_factor, float3 specular, bool legacy);

float3 rend2_baked_light_factors(float geometric_ndotl, float mapped_ndotl);

float rend2_baked_specular_lobe(float roughness, float nh, float nv, float nl);

StaticPbrLighting static_baked_pbr(VertexOut input, float3 albedo, float2 uv, float3 lightmap_color, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface);

StaticPbrLighting evaluate_baked_pbr_value(StaticPbrLighting initial, PbrSurface surface, float3 l, float3 lightmap_color, float deluxe_specular_scale, bool enable_specular, bool legacy);

BevyIrradianceVolumeSample bevy_irradiance_volume_light(float3 world_position, float3 N);

float3x3 rnm_frame(float3 n);

float3 cached_world_layer(float2 uv, uint layer);
float3 cached_world_indirect(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface);

float3 rnm_layer(float2 uv, int layer);

float3 surfel_atlas_layer(float2 uv);

float4 rc_probe_irradiance(float3 position, float3 n);

bool rc_probe_covers(VertexOut input);

bool rc_receiver_covered(VertexOut input);

float3 voxel_probe_indirect(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface);

float3 clustered_dynamic_light_pbr(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface);

float3 evaluate_clustered_pbr_value(PbrSurface surface, float3 h, float3 l, float3 albedo, float3 radiance, float ndotl, bool already_baked);

float legacy_srgb_channel_to_linear(float value);

float3 legacy_authored_fog_color(float3 color);

float openjk_fog_texel_alpha(float texel_x);

float openjk_global_fog_alpha(float forward_normalized);

float4 apply_jump_shade(float4 color, float3 world_position);

float2 local_fog_ray_box(float3 origin, float3 direction, float3 mins, float3 maxs);

float local_brush_fog_distance(float3 world_position);

float4 apply_legacy_fog(float4 color, float3 world_position);

float4 legacy_fog_dither_alpha(float4 fog, float2 pixel_position);

float4 legacy_separate_fog(float3 world_position);

float4 legacy_fog_color_amount(float3 world_position);

float4 apply_ocean_legacy_fog(float4 color, float3 world_position);

bool material_matches_planar_plane(float4 selected_plane);

int planar_slot_for_surface(VertexOut input, bool promoted_environment);

float4 load_planar_texel(int2 pixel, int2 maximum, int slot);

float4 sample_planar_reflection(float2 fragment_position, int slot, bool soften_environment);

float4 ocean_cubic_weights(float a);

float4 ocean_texture_bicubic(float3 coords);

float ocean_smith_masking_shadowing(float cos_theta, float alpha);

float ocean_ggx_distribution(float cos_theta, float alpha);

float3 ocean_environment(VertexOut input, float3 n, float3 view_dir, float ibl_roughness);

float3 ocean_dynamic_lighting(VertexOut input, float3 n, float3 view_dir, float3 albedo, float roughness);

float3 ocean_indirect_lighting(VertexOut input, float3 n, float3 albedo);

float3 ocean_authored_blend_factor(uint id, float4 src, float4 dst);

float3 ocean_authored_blend(float4 src, float4 dst, uint2 factors);

float ocean_windrow_lod(uint index, uint live_offset, float middle, float far);

float4 ocean_underwater_mirror(float3 world, float3 n, float3 view_dir);

float4 ocean_surface_sample(VertexOut input, bool below);

float baked_luminance(float3 rgb);

float old_sun_texel_visible(int2 pixel, float receiver_depth, float sky_receiver_depth, float depth_bias);

float original_sun_visibility(VertexOut input, float3 normal);

float3 baked_sky_overlay_gain(float2 uv);

float3 baked_indirect_tone(float3 rgb);

float3 baked_file_to_linear(float3 rgb);

float3 baked_linear_to_file(float3 rgb);

float3 subtract_authored_baked_sun(float3 lightmap, float flux, VertexOut input);

float3 sample_authored_baked_sun(float3 lightmap, VertexOut input);

float3 remove_baked_sun(float3 lightmap, float flux, VertexOut input);

float3 adaptive_local_delta(float2 uv);
float3 light_bsp_surface(float3 lightmap, float flux, VertexOut input);

float4 shade_surface(VertexOut vertex, bool front);

float4 legacy_additive_source(float4 source, float waveform, bool has_wave);

float4 encoded_world_output(float4 color);

float4 legacy_rgb_output(float4 color);

bool uses_legacy_constant_tint(uint flags_w);

float4 legacy_constant_sample(float4 texel, float3 rgb, bool encoded_tint);

bool encoded_modulation_stage();

float4 legacy_encoded_modulate(float4 encoded_texel, float4 stage);

float4 base_texel_linear(float4 texel);

float3 legacy_rgb_encode(float3 value);

float3 legacy_rgb_decode(float3 value);

float3 jk2_fast_encode(float3 djk_linear);

float3 jk2_fast_decode(float3 encoded);

float3 implicit_lightmap_rgb(float3 diffuse, float3 lightmap);

float4 classic_three_stage_rgb(VertexOut input, float4 shaded_base);

float additive_time(Material m);

float2 additive_transform_uv(float2 raw, Material m);

float2 additive_untransform_uv(float2 modified, Material m);

AdditiveVertexOut additive_vertex_output(VertexOut base, uint count);

float4 additive_stage_tint(Material m, float4 vertex_color, bool encoded_tint);

float4 additive_weighted_sample(float4 texel, Material m, float4 vertex_color, float3 sky_gain, bool texel_encoded);

float4 additive_fused_contributions(AdditiveVertexOut input, uint count);

float4 promoted_glass(VertexOut input, bool front);

float4 hybrid_rendered_mesh_debug(VertexOut input);

float4 competitive_one_stage(float2 uv);

float4 competitive_one_stage_lit(float2 uv, float2 lm_uv, float4 vertex_color);

float weather_hash12(float2 p);

float2 weather_hash22(float2 p);

float weather_value_noise(float2 p);

float weather_relief(float2 world_xz);

float weather_puddle_cluster(float2 world_xz);

WeatherField weather_default_field();

float weather_exposure_from_cover(float cover_y, float surface_y);

float4 weather_field_load(Texture2D<float4> field, int2 texel);

float weather_slope_slack(float normal_y, float texel_units);

float4 weather_shelter_load(Texture2D<float4> field, int2 texel);

float weather_shelter_window(float4 stats, float cover_y);

WeatherField weather_sample_field(Texture2D<float4> field, float3 world, float2 min_xz, float2 inverse_extent, float normal_y);

WeatherPuddle weather_puddle_shape(WeatherField field, float2 world_xz, float accumulation, float scatter_amount);

float2 weather_ripple_ring(float2 world_xz, float time_seconds, float2 uv_offset, float phase_offset, float cell_size);

float2 weather_capillary_gradient(float2 world_xz, float time_seconds, float2 wind, float rain_strength);

float2 weather_water_gradient(float2 world_xz, float time_seconds, float rain_strength, float2 wind, float detail);

float3 weather_water_normal(float2 gradient, float gain);

float weather_wake_kind_scale(float kind);

float water_fresnel(float cos_theta, float roughness);

float water_ggx_distribution(float n_dot_h, float alpha);

float water_smith_visibility(float n_dot_l, float n_dot_v, float alpha);

float water_specular(float3 normal, float3 view_direction, float3 light_direction, float roughness);

float2 weather_wake_gradient(float3 world);

float weather_material_gloss_response();

float3 weather_facet_normal(float3 world, float3 shading);

WeatherSurfaceResponse weather_surface_response(VertexOut input);

float weather_material_porosity();

float weather_water_like(WeatherSurfaceResponse weather);

float3 weather_wet_albedo(float3 dry, WeatherSurfaceResponse weather);

float weather_ripple_relief(WeatherSurfaceResponse weather);

float3 weather_water_depth_tint(WeatherSurfaceResponse weather);

float weather_wet_roughness(float dry_roughness, WeatherSurfaceResponse weather);

float3 weather_runoff_normal(float3 n, WeatherSurfaceResponse weather);

float3 weather_reflection_normal(float3 base_normal, WeatherSurfaceResponse weather);

float weather_coat_sky_share(float reflection_y);

WeatherCoatEnvironment weather_coat_environment(float3 reflection, float wetness, float puddle);

float weather_coat_strength(WeatherSurfaceResponse weather, float n_dot_v);

float3 weather_surface_coat(VertexOut input, WeatherSurfaceResponse weather);

float3 weather_surface_debug(VertexOut input, WeatherSurfaceResponse weather, uint mode);

float weather_light_specular(float3 normal, float3 view_direction, float3 light_direction, WeatherSurfaceResponse weather);

float3 weather_sun_glint(VertexOut input, WeatherSurfaceResponse weather);

float2 ocean_sky_uv(float s, float t);

float3 sample_map_sky_renderer(float3 direction, float roughness);

float3 foliage_noise_position(float3 position, float4 wind, float variation);

float3 foliage_wind_position(float3 position, uint material_word, float4 wind);

uint surface_material_id(uint material_word);

bool is_authored_snow(uint material_word);

bool ninja_snow_composite_mode();

float ninja_snow_weight(float3 position);

float3 ninja_snow_vertex_offset(float3 position, float3 normal);

NinjaSnowShading ninja_snow_material(float3 position, float3 normal, float3 eye, float3 direction);

bool ninja_snow_receiver_active(uint shell_kind, uint material_word, uint tc_gen, uint flags);

float4 ninja_snow_apply_albedo(float4 base, NinjaSnowShading snow);

bool xz_inside_bounds(float2 position, float4 bounds);

float3x3 footprint_basis(LegacyStampGpu stamp);

float4 sample_stock_footprint(uint kind, float2 uv);

float4 shade_stock_2d_footprints(float3 world_position, float4 color);

float2 snowflow_uv(float2 world_xz);

float snowflow_falloff(float2 world_xz);

float4 snowflow_sample_uv(float2 uv);

float4 snowflow_sample(float2 world_xz);

float snowflow_hash21(float2 p);

float2 snowflow_grad2(float2 i);

float snowflow_noise2(float2 p);

float snowflow_filtered_height(float2 world_xz);

float3 snowflow_deformed_normal(float3 world_position, float3 base_normal);

float4 deform_surface_deformation_vertex(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell);

float3 surface_deformation_vertex_normal(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell);

bool surface_deformation_should_discard(float3 world_position, uint material_word, float3 world_normal, uint shell_kind, float shell_coverage, float2 pixel_position, bool allow_shell);

float4 shade_snowflow_state(float3 world_position, float4 color);

float4 shade_surface_deformation(float3 world_position, float3 world_normal, uint material_word, uint tc_gen, uint shell_kind, float shell_darkness, float4 color);

float2 vanilla_wake_slope(float3 position, uint flags_w, uint flags_z, uint tcgen);

float2 vanilla_wake_uv(float2 uv, float2 slope);

float3 vanilla_wake_normal(float3 normal, float2 slope);

bool static_sun_lightmap_receiver(VertexOut input);

float sample_dynamic_cascade(float3 world_position, float3 normal, int cascade);

float lightmap_moving_sun_visibility(VertexOut input);

float4 static_csm_composed_sun(float3 lightmap, float flux, VertexOut input, float4 refined);

float3 shade_composed_sun(float3 lightmap, float flux, VertexOut input);

bool lamp_raster_receiver_culling_safe();

float sample_baked_local(float2 uv, int layer);

bool composed_lightmap_receiver(VertexOut input);

bool lightmapped_shadow_receiver(VertexOut input);

bool baked_local_receiver(VertexOut input);

bool local_light_already_baked(PointLight light, VertexOut input);

float inferred_lamp_weight(PointLight light, float3 position, float3 normal);

float inferred_lamp_block(PointLight light, VertexOut input);

float3 remove_inferred_blocked(float3 color, float blocked);

float3 shade_original_lamp_shadows(float3 lightmap, VertexOut input);

float3 shade_baked_local(float3 lightmap, VertexOut input);

float3 baked_local_total(VertexOut input);

bool shadow_coverage_contains(uint4 mask, float2 ndc);


float tc_stretch_wave(uint kind, float phase) {
let x = frac(phase);
    if ((kind == 0u)) { return sin(x * 6.28318530718); }
    if ((kind == 1u)) { return djk_select(djk_select(2.0 - 4.0*x, 4.0*x - 4.0, x >= 0.75), 4.0*x, x < 0.25); }
    if ((kind == 2u)) { return djk_select(-1.0, 1.0, x < 0.5); }
    if ((kind == 3u)) { return x; }
    if ((kind == 4u)) { return 1.0 - x; }
    
    let n0 = floor(phase);
    let t = frac(phase);
    let a = frac(sin(n0 * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((n0 + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, t*t*(3.0 - 2.0*t));
}


uint material_flags() {
return (material.header.z & ~MATERIAL_KEY_FLAGS_MASK) | (MATERIAL_KEY_FLAGS & MATERIAL_KEY_FLAGS_MASK);
}


uint material_flags_w() {
return (material.header.w & ~MATERIAL_KEY_FLAGS_W_MASK) | (MATERIAL_KEY_FLAGS_W & MATERIAL_KEY_FLAGS_W_MASK);
}


uint material_tc_gen() {
if ((MATERIAL_KEY_TC_GEN != 4294967295u)) {
        return MATERIAL_KEY_TC_GEN;
    }
    return material.header.x;
}


bool material_alpha_rejects(float alpha) {
let cutoff = material.params.x;
    if ((MATERIAL_KEY_ALPHA_FUNC == 1u)) {
        return false;
    }
    if ((MATERIAL_KEY_ALPHA_FUNC == 2u)) {
        return alpha < cutoff;
    }
    if ((MATERIAL_KEY_ALPHA_FUNC == 3u)) {
        return alpha >= -cutoff;
    }
    return (cutoff > 0.0 && alpha < cutoff) || (cutoff < 0.0 && alpha >= -cutoff);
}


float2 static_ao_vertex_uv(uint vertex_index, uint instance_index) {
if ((!ENABLE_STATIC_BSP_AO_ATLAS || instance_index != 0u
        || vertex_index >= djk_length_static_ao_atlas_uv())) {
        return float2(-1.0);
    }
    return static_ao_atlas_uv[vertex_index];
}


float static_ao_visibility(float ao, float2 uv) {
if ((ENABLE_STATIC_BSP_AO_ATLAS && ao > 2.0)) {
        return 1.0 - textureSampleLevel(static_ao_atlas, static_lightgrid_sampler, uv, 0.0).r;
    }
    return clamp(ao, 0.0, 1.0);
}


uint coastal_hash(int2 coordinate) {
return (uint(coordinate.x)*73856093u)^(uint(coordinate.y)*19349663u);
}


uint coastal_cell(int2 coordinate) {
let tile=int2(floor(float2(coordinate)/16.0));
    let local=coordinate-tile*16;
    var index=coastal_hash(tile)&coastal_params.control.y;
    for (var probe=0u;probe<=coastal_params.control.y;probe++) {
        let record=coastal_lookup[index];
        if ((record.w==0)) {return 0xffffffffu;}
        if ((all(record.xy==tile))) {
            let address=uint(record.z+local.y*16+local.x);
            if ((coastal_params.control.w!=0u)) {return asuint(coastal_lookup[address/4u][address%4u]);}
            return address;
        }
        index=(index+1u)&coastal_params.control.y;
    }
    return 0xffffffffu;
}


bool coastal_open_at(int2 coordinate, uint axis) {
let k=coastal_cell(coordinate);if ((k==0xffffffffu)) {return false;}
    return (uint(djk_coastal_record(k).accounting.w)&(1u<<axis))!=0u;
}


bool coastal_connected(int2 a, int2 b) {
let delta=b-a;if ((all(delta==int2(0)))) {return true;}
    let x=djk_select(0u,1u,delta.x>0);let y=djk_select(2u,3u,delta.y>0);
    if ((delta.x==0)) {return coastal_open_at(a,y);}
    if ((delta.y==0)) {return coastal_open_at(a,x);}
    return (coastal_open_at(a,x)&&coastal_open_at(int2(b.x,a.y),y))
        ||(coastal_open_at(a,y)&&coastal_open_at(int2(a.x,b.y),x));
}


bool ocean_sky_exterior(float2 position) {
return ocean.authored_plane.w > 1.5
        && (any(position < ocean.authored_bounds.xy)
            || any(position > ocean.authored_bounds.zw));
}


CoastalSample sample_coastal(float3 position) {
CoastalSample result = (CoastalSample)0;
    result.field=float4(0.0);result.slope=float2(0.0);
    
    if ((ocean_sky_exterior(position.xz) || coastal_params.control.x==0u
        || coastal_surface.Load(0)!=0u || ocean.authored_plane.w<0.5
        || abs(ocean.spray_planes[0].z-coastal_params.grid.w)>0.1
        || abs(position.y-coastal_params.grid.z)>0.5)) {return result;}
    let cell=position.xz*float2(1.0,-1.0)/coastal_params.grid.x-float2(0.5);
    let base=int2(floor(cell));let blend=frac(cell);
    let anchor=int2(floor(cell+float2(0.5)));
    let alpha=coastal_params.limits.x;
    var total=0.0;var retained=0.0;
    for (var corner=0u;corner<4u;corner++) {
        let offset=int2(int(corner&1u),int(corner>>1u));
        if ((!coastal_connected(anchor,base+offset))) {continue;}
        let k=coastal_cell(base+offset);if ((k==0xffffffffu)) {continue;}
        let record=djk_coastal_record(k);
        let djk_sample=lerp(record.previous,record.current,alpha);
        let geometric_weight=djk_select(1.0-blend.x,blend.x,offset.x==1)*djk_select(1.0-blend.y,blend.y,offset.y==1);
        retained+=geometric_weight;
        let w=geometric_weight*djk_sample.w;
        result.field=float4(result.field.xyz+djk_sample.xyz*w,result.field.w);
        result.slope+=lerp(record.slopes.xy,record.slopes.zw,alpha)*w;
        total+=w;
    }
    if ((total>0.00001)) {result.field=float4(result.field.xyz/total,result.field.w);result.slope/=total;}
    result.field.w=total/max(retained,0.00001);
    return result;
}


float4 sample_ocean_interaction(float3 position) {
if ((ocean_interaction.domains[0].controls.w < 0.5)) { return float4(0.0); }
    let body_bounds = djk_select(ocean.authored_bounds, ocean.spray_bounds[0], ocean.authored_plane.w > 0.5);
    let body_id = djk_select(0.0, ocean.spray_planes[0].z+1.0, ocean.authored_plane.w > 0.5);
    for (var i = 0u; i < 4u; i++) {
        let domain = ocean_interaction.domains[i];
        if ((domain.controls.x < 0.5 || abs(domain.identity.x-body_id) > 0.1 || abs(domain.region.w-position.y) > 0.5
            || any(abs(domain.bounds-body_bounds) > float4(0.1)))) { continue; }
        let uv = (position.xz-domain.region.xy)*domain.region.z;
        if ((any(uv < float2(0.0)) || any(uv > float2(1.0)))) { return float4(0.0); }
        let field = textureSampleLevel(ocean_interaction_field, ocean_sampler, uv, int(i), 0.0);
        return float4(field.xyz*domain.controls.z, domain.controls.y);
    }
    return float4(0.0);
}


float world_specular_alpha(float3 position, float3 normal, float3 viewer) {
let light_delta = float3(-960.0, 96.0, -1980.0) - position;
    let view_delta = viewer - position;
    let light = light_delta * rsqrt(max(dot(light_delta, light_delta), 1e-12));
    let view = view_delta * rsqrt(max(dot(view_delta, view_delta), 1e-12));
    let n = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let reflected = 2.0 * dot(n, light) * n - light;
    let l = clamp(dot(reflected, view), 0.0, 1.0);
    let l2 = l * l;
    return floor(l2 * l2 * 255.0) / 255.0;
}


float wave_noise(float t) {
let i = floor(t);
    let u = frac(t);
    let s = u * u * (3.0 - 2.0 * u);
    let a = frac(sin(i * 127.1) * 43758.5453) * 2.0 - 1.0;
    let b = frac(sin((i + 1.0) * 127.1) * 43758.5453) * 2.0 - 1.0;
    return lerp(a, b, s);
}


float wave_value(uint func, float4 p, float time) {
let x = frac(p.z + time * p.w);
    var v = 0.0;
    if ((func == 0u)) {
        v = sin(x * 6.28318530718);
    } else if ((func == 1u)) {
        v = djk_select(djk_select(2.0 - 4.0 * x, 4.0 * x - 4.0, x >= 0.75), 4.0 * x, x < 0.25);
    } else if ((func == 2u)) {
        v = djk_select(-1.0, 1.0, x < 0.5);
    } else if ((func == 3u)) {
        v = x;
    } else if ((func == 4u)) {
        v = 1.0 - x;
    } else {
        v = wave_noise((time + p.z) * p.w);
    }
    return p.x + v * p.y;
}


float rgb_wave_glow(uint func, float4 p, float time) {
var v = wave_value(func, p, time);
    if ((func < 5u && (camera.render_flags.y & (131072u | 262144u)) != 0u)) {
        v = v * 0.5;
    }
    return clamp(v, 0.0, 1.0);
}


bool jk2_encoded_wave() {
return (camera.render_flags.y & 524288u) != 0u;
}


float rgb_wave_color(uint func, float4 p, float time) {
let g = rgb_wave_glow(func, p, time);
    if ((jk2_encoded_wave())) {
        return djk_select(pow((g + 0.055) / 1.055, 2.4), g / 12.92, g <= 0.04045);
    }
    return g;
}


float shader_stage_time() {
let elapsed = camera.camera_pos_time.w - material.params.w;
    return djk_select(elapsed, min(elapsed, material.vector_t.w), material.vector_t.w > 0.0);
}


float4 apply_wave_gens(float4 color) {
var djk_out = color;
    let time = shader_stage_time();
    if (((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u)) {
        let g = rgb_wave_color(material.wave_funcs.x, material.wave_rgb, time);
        djk_out = float4(float3(g), djk_out.a);
    }
    if (((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u)) {
        djk_out.a = clamp(wave_value(material.wave_funcs.y, material.wave_alpha, time), 0.0, 1.0);
    }
    return djk_out;
}


float2 apply_tc_mods(float2 base_uv, float3 world_pos) {
var uv = base_uv;
    let time = shader_stage_time();
    for (var i = 0u; i < 4u; i = i + 1u) {
        if ((i >= material.header.y)) {
            break;
        }
        let a = material.mods[i * 2u];
        let b = material.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if ((kind == 1u)) {
            
            
            
            let scroll = a.yz * time;
            uv = uv + scroll - floor(scroll);
        }
        if ((kind == 2u)) {
            uv = uv * a.yz;
        }
        if ((kind == 3u)) {
            
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        }
        if ((kind == 4u)) {
            uv = float2(
                uv.x * a.y + uv.y * a.z + a.w,
                uv.x * b.x + uv.y * b.y + b.z
            );
        }
        if ((kind == 6u)) {
            let value = a.y + a.z * tc_stretch_wave(uint(b.y + 0.5), djk_select(a.w + time*b.x, (time+a.w)*b.x, uint(b.y + 0.5) == 5u));
            if ((abs(value) > 1.0e-6)) {
                uv = (uv - float2(0.5)) / value + float2(0.5);
            }
        }
        if ((kind == 5u)) {
            let now = a.w + time * b.x;
            let wave = float2(
                sin((now + (world_pos.x + world_pos.y) * 0.0009765625) * 6.28318530718) * a.z,
                sin((now - world_pos.z * 0.0009765625) * 6.28318530718) * a.z
            );
            uv = uv + wave;
        }
    }
    return uv;
}


float2 generated_uv(VertexIn input) {
var uv = input.uv;
    if ((material_tc_gen() == 1u)) {
        uv = input.lightmap_uv;
    }
    if ((material_tc_gen() == 2u)) {
        uv = float2(
            dot(input.position, material.vector_s.xyz),
            dot(input.position, material.vector_t.xyz)
        );
    }
    if ((material_tc_gen() == 3u)) {
        
        
        
        let n = normalize(input.normal);
        let view = normalize(camera.camera_pos_time.xyz - input.position);
        let reflected = reflect(-view, n);
        
        
        uv = float2(0.5 - reflected.z * 0.5, 0.5 - reflected.y * 0.5);
    }

    return apply_tc_mods(uv, input.position);
}


bool is_ocean_vertex(VertexIn input) {
return input.static_ao < -0.5;
}


float2 ocean_clipmap_center(VertexIn input) {
let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = djk_select(input.uv, ocean.authored_bounds.xy, use_uniform_bounds);
    let maximum = djk_select(input.lightmap_uv, ocean.authored_bounds.zw, use_uniform_bounds);
    let static_step = djk_select(max(ocean.clipmap.z,1.0),input.color.b,input.color.b > 0.0);
    let step = djk_select(static_step,max(ocean.wind_motion.w,1.0),promoted_dynamic);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let origin = djk_select(clamp(ocean.clipmap.xy,minimum,maximum),ocean.clipmap.xy,sky_enabled);
    return round(origin / step) * step;
}


float3 ocean_clipmap_position(VertexIn input) {
let promoted_dynamic = ocean.authored_plane.w > 0.5;
    let use_uniform_bounds = ocean.authored_plane.x > 0.0 || promoted_dynamic;
    let minimum = djk_select(input.uv, ocean.authored_bounds.xy, use_uniform_bounds);
    let maximum = djk_select(input.lightmap_uv, ocean.authored_bounds.zw, use_uniform_bounds);
    let static_step = djk_select(max(ocean.clipmap.z,1.0),input.color.b,input.color.b > 0.0);
    let step = djk_select(static_step,max(ocean.wind_motion.w,1.0),promoted_dynamic);
    let sky_enabled = promoted_dynamic && ocean.authored_plane.w > 1.5;
    let centre = ocean_clipmap_center(input);

    var offset = input.position.xz;
    if ((promoted_dynamic)) {
        
        
        
        
        let spacing = max(input.color.r, 1.0e-4);
        let vertex_half = max(abs(input.color.g), 1.0);
        let requested_half = max(ocean.authored_plane.y, 1.0);
        let active_half = djk_select(
            min(requested_half, vertex_half),
            min(max(32.0, requested_half * 0.5), vertex_half),
            input.color.g < 0.0
        );
        let cell = round(input.position.xz / spacing);
        let on_outer_edge = max(abs(cell.x), abs(cell.y)) >= active_half - 0.25;
        if ((on_outer_edge && spacing < step - 0.25)) {
            let parent = spacing * 2.0;
            offset = round(offset / parent) * parent;
        }
    } else {
        let snap = input.color.g;
        if ((snap > 0.0)) {
            offset = round(offset / snap) * snap;
        }
    }
    let unfolded = centre + offset;
    let folded = djk_select(clamp(unfolded, minimum, maximum), unfolded, sky_enabled);
    
    
    let vertex_height = djk_select(input.position.y, ocean.spray_planes[0].x, promoted_dynamic);
    return float3(folded.x, djk_select(vertex_height, ocean.authored_plane.y, ocean.authored_plane.x > 0.0), folded.y);
}


bool ocean_mask_contains(int slot, float2 p) {
if ((slot < 0 || slot >= 8)) {
        return true;
    }
    let range = ocean.mask_ranges[slot];
    let count = uint(range.y);
    let bounds = ocean.mask_bounds[slot];
    if ((range.z > 0.5)) {
        
        
        if ((any(p < bounds.xy) || any(p > bounds.zw))) {
            for (var i = 0u; i < uint(range.z); i = i + 1u) {
                let segment = ocean.sky_segments[i];
                let side = uint(segment.w);
                if (((side == 1u && p.x <= segment.x + 2.0 && p.y >= segment.y && p.y <= segment.z)
                    || (side == 2u && p.x >= segment.x - 2.0 && p.y >= segment.y && p.y <= segment.z)
                    || (side == 3u && p.y <= segment.x + 2.0 && p.x >= segment.y && p.x <= segment.z)
                    || (side == 4u && p.y >= segment.x - 2.0 && p.x >= segment.y && p.x <= segment.z))) {
                    return true;
                }
            }
            
            
            let xside = djk_select(djk_select(0u, 2u, p.x > bounds.z), 1u, p.x < bounds.x);
            let zside = djk_select(djk_select(0u, 4u, p.y > bounds.w), 3u, p.y < bounds.y);
            if ((xside != 0u && zside != 0u)) {
                let xc = djk_select(bounds.z, bounds.x, xside == 1u);
                let zc = djk_select(bounds.w, bounds.y, zside == 3u);
                var found_x = false;
                var found_z = false;
                for (var i = 0u; i < uint(range.z); i = i + 1u) {
                    let s = ocean.sky_segments[i];
                    let side = uint(s.w);
                    if ((side == xside && zc >= s.y - 2.0 && zc <= s.z + 2.0)) { found_x = true; }
                    if ((side == zside && xc >= s.y - 2.0 && xc <= s.z + 2.0)) { found_z = true; }
                }
                if ((found_x && found_z)) { return true; }
            }
            return false;
        }
    }
    if ((count == 0u)) { return true; }
    if ((any(p < bounds.xy) || any(p > bounds.zw))) { return false; }
    let tile_xy = uint2(clamp(
        floor((p - bounds.xy) / max(bounds.zw - bounds.xy, float2(1.0e-4)) * 8.0),
        float2(0.0), float2(7.0)));
    let tile = tile_xy.y * 8u + tile_xy.x;
    let code = (ocean.mask_tiles[slot][tile >> 4u] >> ((tile & 15u) * 2u)) & 3u;
    if ((code == 1u)) { return false; }
    if ((code == 2u)) { return true; }
    let first = uint(range.x);
    let tolerance = 0.75;
    for (var i = 0u; i < count; i = i + 1u) {
        let t0 = ocean.mask_triangles[(first + i) * 2u];
        let t1 = ocean.mask_triangles[(first + i) * 2u + 1u];
        let a = t0.xy;
        let b = t0.zw;
        let c = t1.xy;

        
        
        
        
        let lo = min(a, min(b, c)) - float2(tolerance);
        let hi = max(a, max(b, c)) + float2(tolerance);
        if ((any(p < lo) || any(p > hi))) {
            continue;
        }

        let ab = b - a;
        let bc = c - b;
        let ca = a - c;
        let e0 = (ab.x * (p.y - a.y) - ab.y * (p.x - a.x)) / max(length(ab), 1.0e-4);
        let e1 = (bc.x * (p.y - b.y) - bc.y * (p.x - b.x)) / max(length(bc), 1.0e-4);
        let e2 = (ca.x * (p.y - c.y) - ca.y * (p.x - c.x)) / max(length(ca), 1.0e-4);
        if (((e0 >= -tolerance && e1 >= -tolerance && e2 >= -tolerance)
            || (e0 <= tolerance && e1 <= tolerance && e2 <= tolerance))) {
            return true;
        }
    }
    return false;
}


float promoted_ocean_edge_weight(float3 position, float2 mesh_center) {
if ((floor(ocean.appearance_a.w) < 0.5 || ocean.authored_plane.w < 0.5)) { return 1.0; }
    
    
    let radius = ocean.appearance_c.w;
    if ((radius <= 0.0)) { return 1.0; }
    
    
    
    let seam_cell = min(max(ocean.wind_motion.w, 1.0), radius / max(ocean.authored_plane.y, 1.0));
    let seam_fade = max(seam_cell * 2.0, 1.0);
    let outer_distance = radius - max(abs(position.x-mesh_center.x),
        abs(position.z-mesh_center.y));
    return smoothstep(0.0, seam_fade, outer_distance);
}


float4 sample_ocean_displacement(float3 position, bool is_ocean, float2 mesh_center) {
if ((!is_ocean)) {
        return float4(0.0);
    }
    let edge_weight = promoted_ocean_edge_weight(position, mesh_center);
    if ((edge_weight <= 0.0)) { return float4(0.0); }
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let camera_distance_m = distance(position, camera.camera_pos_time.xyz) / units_per_meter;
    
    
    let distance_factor = min(exp(-(camera_distance_m - 150.0) * 0.007), 1.0);
    let world_m = position.xz / units_per_meter;
    var displacement_m = float3(0.0);
    var crest_scale = 1.0;
    
    
    
    
    
    var medium_weight = 0.0;
    var far_weight = 0.0;
    if ((ocean.appearance_c.y > 0.5)) {
        let half_cells = djk_select(128.0, max(ocean.authored_plane.y,1.0), ocean.authored_plane.w > 0.5);
        let base_spacing = ocean.appearance_c.z;
        let square_radius = max(abs(position.x-mesh_center.x),abs(position.z-mesh_center.y));
        let near_seam = half_cells * base_spacing * 2.0;
        let middle_seam = half_cells * base_spacing * 4.0;
        
        medium_weight = smoothstep(near_seam,near_seam+base_spacing*16.0,square_radius);
        far_weight = smoothstep(middle_seam,middle_seam+base_spacing*32.0,square_radius);
    }
    if (ocean.map_scales[0].z > 0.0) {
    for (var i = 0u; i < 3u; i = i + 1u) {
        let scale = ocean.map_scales[i];
        let uv=world_m * float2(1.0,-1.0) * scale.xy;
        float4 djk_sample = (float4)0;
        
        
        
        if ((far_weight >= 1.0)) {
            djk_sample=textureSampleLevel(ocean_displacement_far,ocean_sampler,uv,int(i),0.0);
        } else if ((medium_weight >= 1.0 && far_weight <= 0.0)) {
            djk_sample=textureSampleLevel(ocean_displacement_medium,ocean_sampler,uv,int(i),0.0);
        } else if ((medium_weight <= 0.0)) {
            djk_sample=textureSampleLevel(ocean_displacement,ocean_sampler,uv,int(i),0.0);
        } else {
            let medium=textureSampleLevel(ocean_displacement_medium,ocean_sampler,uv,int(i),0.0);
            if ((far_weight > 0.0)) {
                let far=textureSampleLevel(ocean_displacement_far,ocean_sampler,uv,int(i),0.0);
                djk_sample=lerp(medium,far,far_weight);
            } else {
                let live=textureSampleLevel(ocean_displacement,ocean_sampler,uv,int(i),0.0);
                djk_sample=lerp(live,medium,medium_weight);
            }
        }
        displacement_m += djk_sample.xyz * float3(1.0,1.0,-1.0) * scale.z;
        if (djk_sample.w < 0.0) { crest_scale = -djk_sample.w; }
    }
    }
    displacement_m.x *= ocean.swell_motion.z;
    displacement_m.z *= ocean.swell_motion.z;
    let phase = dot(world_m, ocean.swell.xy) * ocean.swell.z - ocean.swell_motion.x * ocean.swell_motion.w;
    let horizontal = ocean.swell.w * ocean.swell_motion.y * cos(phase) * crest_scale;
    displacement_m += float3(ocean.swell.x * horizontal, ocean.swell.w * sin(phase), ocean.swell.y * horizontal);
    let coastal=sample_coastal(position);
    
    
    displacement_m=lerp(displacement_m,float3(0.0,coastal.field.x/units_per_meter,0.0),coastal.field.w);
    
    
    let interaction = sample_ocean_interaction(position);
    displacement_m.y += interaction.x / units_per_meter;
    
    
    if ((ocean.hybrid_eye.y > 0.5)) {
        let eye_distance_m = distance(position.xz, camera.camera_pos_time.xz) / units_per_meter;
        displacement_m.y += ocean.hybrid_eye.x * (1.0 - smoothstep(0.0, 60.0, eye_distance_m));
    }
    
    
    return float4(displacement_m * distance_factor * edge_weight,
        displacement_m.y * edge_weight);
}


float3 pbr_lightgrid_uvw(float3 position, float3 origin, float3 inverse_size, float3 bounds) {
let grid = clamp((position - origin) * inverse_size, float3(0.0), max(bounds - float3(1.0), float3(0.0)));
    return (grid + float3(0.5)) / max(bounds, float3(1.0));
}


float3 pbr_lightgrid_direction(float3 encoded, float3 geometric_normal) {
let direction = encoded * 2.0 - float3(1.0);
    if ((dot(direction, direction) > 1e-5)) {
        let normalized = normalize(direction);
        if ((dot(normalized, geometric_normal) > 0.2)) { return normalized; }
    }
    return geometric_normal;
}


VertexLightgridSample sample_vertex_static_lightgrid(float3 world_position, float3 geometric_normal) {
VertexLightgridSample result = (VertexLightgridSample)0;
    result.direction = float4(0.0);
    result.lighting = float4(0.0);
    let has_pbr_brdf_map = (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    if ((!PBR_VERTEX_LIGHTGRID
        || !ENABLE_PBR
        || !ENABLE_DELUXE
        || static_lightgrid.origin_enabled.w < 0.5
        || (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_VERTEX_LIT)) == 0u
        || !has_pbr_brdf_map)) {
        return result;
    }
    let jka_position = float3(world_position.x, -world_position.z, world_position.y);
    let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
        static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
    let sampled = textureSampleLevel(static_lightgrid_direction, static_lightgrid_sampler, uvw, 0.0);
    if ((sampled.a > 0.0)) {
        
        
        
        let direction = pbr_lightgrid_direction(sampled.rgb, geometric_normal);
        result.direction = float4(direction, 1.0);
    }
    return result;
}


float q3map_effective_distance(PointLight light, float distance_to_light) {
let extra_distance = max(light.shadow.z, 0.0);
    return max(16.0, sqrt(distance_to_light * distance_to_light + extra_distance * extra_distance));
}


float q3map_surface_angle(PointLight light, float ndotl) {
if ((light.shadow.y <= 0.5)) {
        return ndotl;
    }
    
    
    if ((light.emitter.w > -1.5)) {
        return 1.0;
    }
    var angle = ndotl;
    if ((light.emitter.w < -2.0001)) {
        let angle_scale = max(-light.emitter.w - 2.0, 1.0e-5);
        angle = min(angle / angle_scale, 1.0);
    }
    return max(angle, 0.0);
}


float local_light_attenuation(PointLight light, float distance_to_light) {
let radius = max(light.position_radius.w, 1.0);
    if ((light.shadow.y < 0.0)) {
        
        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    if ((light.shadow.w >= 0.5)) {
        
        
        
        let x = distance_to_light / radius;
        if ((lighting_settings.map_minlight.w > 0.5)) {
            
            
            
            let x2 = x * x;
            let window = clamp(1.0 - x2 * x2, 0.0, 1.0);
            return window * window * (0.25 / (0.25 + x2)) * 2.04;
        }
        return max(1.0 - x * x, 0.0);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    return edge * edge;
}


float q3map_light_scalar(PointLight light, float distance_to_light, float surface_angle) {
let intensity = light.color_intensity.a;
    let distance = q3map_effective_distance(light, distance_to_light);
    if ((light.shadow.y > 1.5)) {
        
        
        return max(intensity * surface_angle / (distance * distance), 0.0);
    }
    if ((light.shadow.y > 0.5)) {
        
        
        
        
        let radius = max(light.position_radius.w, 1.0);
        return intensity * (1.0 / 8000.0) * max(surface_angle - distance / radius, 0.0);
    }
    return 0.0;
}


bool q3map_fast_contribution_visible(float light_scalar) {
return light_scalar > (1.0 / 255.0);
}


float local_light_surface_scale(PointLight light) {
if ((light.shadow.y < 0.0)) {
        return 0.318309886; 
    }
    if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
        return 1.0;
    }
    return 0.35;
}


float3 transient_vertex_dlight(float3 world_position, float3 world_normal) {
if ((!ENABLE_VERTEX_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return float3(0.0);
    }
    let start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let end = min(lighting_settings.values.y, start + 32u);
    let normal = normalize(world_normal);
    var result = float3(0.0);
    for (var i = start; i < end; i += 1u) {
        let light = dynamic_lights[i];
        if ((light.shadow.w < 0.5)) { continue; }
        let delta = light.position_radius.xyz - world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if ((distance_to_light <= 0.0001 || distance_to_light >= radius)) { continue; }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        if ((ndotl <= 0.0)) { continue; }
        let emission_visibility = emitter_visibility(light, light_direction);
        if ((emission_visibility <= 0.0)) { continue; }
        if ((light.shadow.y < 0.0)) {
            result += light.color_intensity.rgb * light.color_intensity.a
                * local_light_attenuation(light, distance_to_light) * ndotl * local_light_surface_scale(light);
            continue;
        }
        let falloff = max(1.0 - distance_to_light / radius, 0.0);
        result += light.color_intensity.rgb * light.color_intensity.a
            * (falloff * falloff) * ndotl * emission_visibility * 2.20;
    }
    return result;
}


float4 baked_additive_vertex_gain(float4 color, float packed_rgb) {
let packed = uint(round(packed_rgb));
    let authored = float3(float((packed >> 16u) & 255u),
        float((packed >> 8u) & 255u), float(packed & 255u)) / 255.0;
    
    
    
    
    let gain = color.rgb / max(authored, float3(1.0 / 255.0));
    return float4(clamp(gain, float3(0.0), float3(1.0)), color.a);
}


VertexOut world_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id) {
VertexOut output = (VertexOut)0;
    
    
    let allow_shell = !ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u;
    let ocean_vertex = is_ocean_vertex(input);
    var source_position = input.position;
    var source_normal = input.normal;
    var ocean_grid_center = float2(0.0);
    if ((ocean_vertex)) {
        ocean_grid_center = ocean_clipmap_center(input);
        source_position = ocean_clipmap_position(input);
        source_normal = float3(0.0, 1.0, 0.0);
    }
    var deformation = float4(source_position, 0.0);
    if ((ENABLE_SURFACE_DEFORMATION)) {
        deformation = deform_surface_deformation_vertex(
            source_position,
            source_normal,
            material_flags_w(),
            instance_index,
            allow_shell
        );
    }
    let ocean_sample = sample_ocean_displacement(deformation.xyz, ocean_vertex, ocean_grid_center);
    let ocean_displacement_m = ocean_sample.xyz;
    let world_position = foliage_wind_position(
        deformation.xyz + ocean_displacement_m * max(ocean.ocean_info.z, 0.001),
        material_flags_w(), camera.foliage_wind);
    output.clip_position = mul(float4(world_position, 1.0), camera.view_proj);
    if ((ocean_vertex && output.clip_position.w > 0.0)) {
        
        
        
        
        
        output.clip_position.z = max(output.clip_position.z, output.clip_position.w * 0.000001);
    }
    output.uv = float2(0.0);
    if ((!ocean_vertex)) {
        output.uv = generated_uv(input);
    }
    output.lightmap_uv = input.lightmap_uv;
    output.color = input.color;
    if (((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) {
        output.color = baked_additive_vertex_gain(input.color, input.lightmap_uv.x);
    }
    output.sky_dir_ao = float4(world_position - camera.camera_pos_time.xyz, input.static_ao);
    if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5)) {
        
        output.sky_dir_ao = float4(0.0,0.0,0.0,input.static_ao);
    }
    output.world_position = world_position;
    output.world_normal = normalize(source_normal);
    if ((ENABLE_SURFACE_DEFORMATION)) {
        output.world_normal = surface_deformation_vertex_normal(
            source_position, source_normal, material_flags_w(), instance_index, allow_shell
        );
    }
    if (((material_flags_w() & MATERIAL_FLAG_WORLD_SPECULAR_ALPHA) != 0u)) {
        output.color.a = world_specular_alpha(world_position, output.world_normal, camera.camera_pos_time.xyz);
    }
    output.baked_sun_fit = float4(0.0);
    if ((ENABLE_BAKED_SUN_RELIGHT && instance_index == 0u)) {
        let surface_count = djk_length_legacy_dlight_surface_masks() / 5u;
        if ((legacy_dlight_surface_id < surface_count)) {
            let base = surface_count + legacy_dlight_surface_id * 4u;
            output.baked_sun_fit = asfloat(uint4(
                legacy_dlight_surface_masks[base], legacy_dlight_surface_masks[base + 1u],
                legacy_dlight_surface_masks[base + 2u], legacy_dlight_surface_masks[base + 3u]));
        }
    }
    output.vertex_dlight = transient_vertex_dlight(world_position, output.world_normal);
    output.shell_kind = djk_select(0u, 1u, instance_index != 0u);
    output.shell_coverage = deformation.w;
    output.ocean_wave_height = ocean_sample.w;
    output.ocean_uv_m = deformation.xz / max(ocean.ocean_info.z, 0.001);
    
    
    let ocean_mask_slot = djk_select(input.color.a, ocean.spray_planes[0].z, ocean.authored_plane.w > 0.5);
    output.ocean_vertex = djk_select(0.0, 2.0 + ocean_mask_slot, ocean_vertex);
    let vertex_lightgrid = sample_vertex_static_lightgrid(world_position, output.world_normal);
    output.pbr_lightgrid_direction = vertex_lightgrid.direction;
    output.pbr_lightgrid_lighting = vertex_lightgrid.lighting;
    
    
    
    
    
    var legacy_dlight_bits = 0u;
    if ((ENABLE_LEGACY_DLIGHTS)) {
        legacy_dlight_bits = 0xffffffffu;
        if ((instance_index == 0u && legacy_dlight_surface_id != 0xffffffffu)) {
            if ((legacy_dlight_surface_id < djk_length_legacy_dlight_surface_masks())) {
                legacy_dlight_bits = legacy_dlight_surface_masks[legacy_dlight_surface_id];
            } else {
                legacy_dlight_bits = 0u;
            }
        }
    }
    output.legacy_dlight_bits = legacy_dlight_bits;
    return output;
}


VertexIn autosprite_input(VertexIn original) {
var input = original;
    if ((original.normal.z == -1337.0)) {
        let right = normalize(float3(
            camera.unjittered_view_proj[0].x,
            camera.unjittered_view_proj[1].x,
            camera.unjittered_view_proj[2].x));
        let up = normalize(float3(
            camera.unjittered_view_proj[0].y,
            camera.unjittered_view_proj[1].y,
            camera.unjittered_view_proj[2].y));
        input.position = original.position + right * original.normal.x + up * original.normal.y;
        input.normal = -normalize(camera.camera_forward.xyz);
    }
    return input;
}


float3 billboard_oct_decode(float2 e) {
var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    if ((n.z < 0.0)) {
        n.x = (1.0 - abs(e.y)) * djk_select(-1.0, 1.0, e.x >= 0.0);
        n.y = (1.0 - abs(e.x)) * djk_select(-1.0, 1.0, e.y >= 0.0);
    }
    return normalize(n);
}


VertexIn autosprite2_input(VertexIn original) {
var input = original;
    var major = original.normal;
    var half_width = original.lightmap_uv.x;
    var prepared = original.lightmap_uv.y == -1337.0;
    
    
    if ((!prepared && original.normal.z > 2048.0)) {
        major = billboard_oct_decode(original.normal.xy);
        half_width = original.normal.z - 8192.0;
        prepared = true;
    }
    if ((prepared)) {
        let minor = cross(major, camera.camera_forward.xyz);
        let length_sq = dot(minor, minor);
        if ((length_sq > 0.000001)) {
            input.position = original.position + minor * (half_width * rsqrt(length_sq));
            input.normal = normalize(cross(major, minor));
        } else {
            input.normal = normalize(major);
        }
    }
    return input;
}


[shader("vertex")]
VertexOut vs_autosprite(VertexIn input, uint instance_index : SV_InstanceID) {
return world_vertex(autosprite_input(input), instance_index, 0xffffffffu);
}


[shader("vertex")]
VertexOut vs_autosprite_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return world_vertex(autosprite_input(input), instance_index, legacy_dlight_surface_id);
}


[shader("vertex")]
VertexOut vs_autosprite2(VertexIn input, uint instance_index : SV_InstanceID) {
return world_vertex(autosprite2_input(input), instance_index, 0xffffffffu);
}


[shader("vertex")]
VertexOut vs_autosprite2_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return world_vertex(autosprite2_input(input), instance_index, legacy_dlight_surface_id);
}


VertexIn moved_shader_input(VertexIn original) {
var input = original;
    let scale = wave_value(material.wave_funcs.z, material.deform_move_wave, shader_stage_time());
    input.position += material.deform_move_vector.xyz * scale;
    return input;
}


[shader("vertex")]
VertexOut vs_move(VertexIn input, uint instance_index : SV_InstanceID) {
return world_vertex(moved_shader_input(input), instance_index, 0xffffffffu);
}


[shader("vertex")]
VertexOut vs_move_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return world_vertex(moved_shader_input(input), instance_index, legacy_dlight_surface_id);
}


float3 material_gi_vertex_coord(uint index, uint instance) {
if ((!ENABLE_VOXEL_GI || voxel_gi.origin_enabled.w <= 4.5 || instance != 0u)) {return float3(0.0);}
    let dim=textureDimensions(voxel_gi_area);
    if ((index>=dim.x*dim.y*dim.z/2u)) {return float3(0.0);}
    let i=index*2u;
    let p=int3(int(i%dim.x),int((i/dim.x)%dim.y),int(i/(dim.x*dim.y)));
    let a=textureLoad(voxel_gi_area,p,0);
    let b=textureLoad(voxel_gi_area,p+int3(1,0,0),0);
    return float3(a.xy+b.xy,a.z);
}


[shader("vertex")]
VertexOut vs_main(VertexIn input, uint instance_index : SV_InstanceID, uint vertex_index : SV_VertexID) {
var output=world_vertex(input, instance_index, 0xffffffffu);
    if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5)) {
        output.sky_dir_ao=float4(material_gi_vertex_coord(vertex_index,instance_index),output.sky_dir_ao.w);
    }
    let ao_uv = static_ao_vertex_uv(vertex_index, instance_index);
    if ((ao_uv.x >= 0.0 && output.ocean_vertex <= 0.5)) {
        output.ocean_uv_m = ao_uv;
        output.sky_dir_ao.w = 3.0;
    }
    return output;
}


[shader("vertex")]
VertexOut vs_main_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID, uint vertex_index : SV_VertexID) {
var output=world_vertex(input, instance_index, legacy_dlight_surface_id);
    if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5)) {
        output.sky_dir_ao=float4(material_gi_vertex_coord(vertex_index,instance_index),output.sky_dir_ao.w);
    }
    let ao_uv = static_ao_vertex_uv(vertex_index, instance_index);
    if ((ao_uv.x >= 0.0 && output.ocean_vertex <= 0.5)) {
        output.ocean_uv_m = ao_uv;
        output.sky_dir_ao.w = 3.0;
    }
    return output;
}


float3x3 geometric_frame(VertexOut input) {
let geometric = normalize(input.world_normal);
    var helper = float3(0.0, 0.0, 1.0);
    if ((abs(geometric.z) > 0.9)) {
        helper = float3(0.0, 1.0, 0.0);
    }
    let tangent = normalize(cross(helper, geometric));
    let bitangent = normalize(cross(geometric, tangent));
    return float3x3(tangent, bitangent, geometric);
}


float3x3 cotangent_frame(VertexOut input) {
let geometric = normalize(input.world_normal);
    let dp1 = ddx(input.world_position);
    let dp2 = ddy(input.world_position);
    let duv1 = ddx(input.uv);
    let duv2 = ddy(input.uv);
    let determinant = duv1.x * duv2.y - duv1.y * duv2.x;
    
    
    
    if ((abs(determinant) <= 1e-4 * length(duv1) * length(duv2))) {
        return geometric_frame(input);
    }
    let tangent = normalize((dp1 * duv2.y - dp2 * duv1.y) / determinant);
    let bitangent = normalize((-dp1 * duv2.x + dp2 * duv1.x) / determinant);
    return float3x3(tangent, bitangent, geometric);
}


float4 companion_sample_height(float2 uv, float2 uv_dx, float2 uv_dy) {
if ((PBR_COMPANION_SAMPLER)) {
        if ((POM_MIP_AWARE)) {
            return textureSampleGrad(height_texture, pbr_sampler, uv, uv_dx, uv_dy);
        }
        return textureSampleLevel(height_texture, pbr_sampler, uv, 0.0);
    }
    if ((POM_MIP_AWARE)) {
        return textureSampleGrad(height_texture, base_sampler, uv, uv_dx, uv_dy);
    }
    return textureSampleLevel(height_texture, base_sampler, uv, 0.0);
}


float4 companion_sample_normal(float2 uv) {
if ((PBR_COMPANION_SAMPLER)) {
        return textureSample(normal_texture, pbr_sampler, uv);
    }
    return textureSample(normal_texture, base_sampler, uv);
}


float2 parallax_uv(VertexOut input, float3x3 shared_frame) {
if ((!ENABLE_POM || (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) == 0u)) {
        return input.uv;
    }
    var frame = shared_frame;
    if ((!PBR_SHARED_TANGENT_FRAME)) {
        frame = cotangent_frame(input);
    }
    let view_world = normalize(camera.camera_pos_time.xyz - input.world_position);
    let view_ts = float3(
        dot(view_world, frame[0]),
        dot(view_world, frame[1]),
        dot(view_world, frame[2])
    );
    if ((view_ts.z <= 0.05)) {
        return input.uv;
    }

    let renderer_height_scale = max(float(pbr_settings.values.z) * 0.001, 0.001);
    let height_scale = djk_select(renderer_height_scale, material.params.y, material.params.y > 0.0);
    let grazing = 1.0 - clamp(view_ts.z, 0.0, 1.0);
    var layer_count = uint(round(lerp(8.0, 24.0, grazing)));
    let uv_dx = ddx(input.uv);
    let uv_dy = ddy(input.uv);
    if ((POM_ADAPTIVE_STEPS)) {
        
        
        
        let uv_per_pixel = max(max(length(uv_dx), length(uv_dy)), 1e-6);
        let max_uv_shift = length((view_ts.xy / max(view_ts.z, 0.1)) * height_scale);
        let displacement_pixels = max_uv_shift / uv_per_pixel;
        if ((displacement_pixels < 0.35)) {
            return input.uv;
        }
        let screen_layers = clamp(ceil(displacement_pixels * 2.0), 4.0, 24.0);
        layer_count = max(4u, min(layer_count, uint(screen_layers)));
    }
    let safe_layer_count = max(layer_count, 1u);
    let layer_depth = 1.0 / float(safe_layer_count);
    let uv_step = (view_ts.xy / max(view_ts.z, 0.1)) * height_scale / float(safe_layer_count);

    var uv = input.uv;
    var previous_uv = uv;
    var current_layer_depth = 0.0;
    let first_height_sample = companion_sample_height(uv, uv_dx, uv_dy);
    var sampled_depth = 1.0 - djk_select(first_height_sample.r, first_height_sample.a, (material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u);
    var previous_sampled_depth = sampled_depth;
    var i = 0u;
    while (true) {
        if ((i >= layer_count || current_layer_depth >= sampled_depth)) {
            break;
        }
        previous_uv = uv;
        previous_sampled_depth = sampled_depth;
        uv -= uv_step;
        current_layer_depth += layer_depth;
        let height_sample = companion_sample_height(uv, uv_dx, uv_dy);
        sampled_depth = 1.0 - djk_select(height_sample.r, height_sample.a, (material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u);
        i += 1u;
    }

    
    
    let after = sampled_depth - current_layer_depth;
    let before = previous_sampled_depth - (current_layer_depth - layer_depth);
    let denominator = after - before;
    var weight = 0.5;
    if ((abs(denominator) >= 1e-5)) {
        weight = clamp(after / denominator, 0.0, 1.0);
    }
    return lerp(uv, previous_uv, weight);
}


float3 cotangent_normal(VertexOut input, float2 uv, float3x3 shared_frame) {
let geometric = normalize(input.world_normal);
    if ((!ENABLE_PBR || (material_flags() & MATERIAL_FLAG_NORMAL_MAP) == 0u)) {
        return geometric;
    }
    var map_normal = companion_sample_normal(uv).xyz * 2.0 - float3(1.0);
    map_normal = normalize(float3(
        map_normal.x * material.pbr_params0.x,
        map_normal.y * material.pbr_params0.y,
        map_normal.z
    ));
    var frame = shared_frame;
    if ((!PBR_SHARED_TANGENT_FRAME)) {
        frame = cotangent_frame(input);
    }
    return normalize(frame[0] * map_normal.x + frame[1] * map_normal.y + frame[2] * map_normal.z);
}


float sample_shadow_map_bevy_hardware(float2 light_local, float depth, int cascade) {
return textureSampleCompareLevel(
        shadow_texture,
        shadow_sampler,
        light_local,
        cascade,
        depth
    );
}


float sample_shadow_map_bevy_castano(float2 light_local, float depth, int cascade) {
let shadow_map_size = float2(textureDimensions(shadow_texture));
    let inv_shadow_map_size = 1.0 / shadow_map_size;
    let uv = light_local * shadow_map_size;
    var base_uv = floor(uv + 0.5);
    let ss = uv.x + 0.5 - base_uv.x;
    let tt = uv.y + 0.5 - base_uv.y;
    base_uv = (base_uv - 0.5) * inv_shadow_map_size;

    let uw0 = 4.0 - 3.0 * ss;
    let uw1 = 7.0;
    let uw2 = 1.0 + 3.0 * ss;
    let u0 = (3.0 - 2.0 * ss) / uw0 - 2.0;
    let u1 = (3.0 + ss) / uw1;
    let u2 = ss / uw2 + 2.0;

    let vw0 = 4.0 - 3.0 * tt;
    let vw1 = 7.0;
    let vw2 = 1.0 + 3.0 * tt;
    let v0 = (3.0 - 2.0 * tt) / vw0 - 2.0;
    let v1 = (3.0 + tt) / vw1;
    let v2 = tt / vw2 + 2.0;

    var sum = 0.0;
    sum += uw0 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v2) * inv_shadow_map_size, depth, cascade);
    return sum * (1.0 / 144.0);
}


float sample_cascade_shadow_legacy(VertexOut input, float3 normal, int cascade) {
let clip = mul(float4(input.world_position, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if ((clip.w <= 0.0)) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = float2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if ((
        uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0
        || ndc.z <= 0.0 || ndc.z >= 1.0
    )) {
        return 1.0;
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let receiver_normal = normalize(normal);
    let slope = 1.0 - max(dot(receiver_normal, -light_direction), 0.0);
    let bias = shadow_settings.params.y * (1.0 + slope * 4.0);
    let texel = 1.0 / max(shadow_settings.params.x, 1.0);
    var visibility = 0.0;
    for (int y = -1; y <= 1; y += 1) {
        for (int x = -1; x <= 1; x += 1) {
            let offset = float2(float(x), float(y)) * texel;
            visibility += textureSampleCompare(
                shadow_texture,
                shadow_sampler,
                uv + offset,
                cascade,
                ndc.z - bias
            );
        }
    }
    return visibility / 9.0;
}


float sample_cascade_shadow_bevy(VertexOut input, float3 normal, int cascade) {
if (shadow_settings.params.w > 1.5) {
        return sample_dynamic_cascade(input.world_position, normal, cascade);
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let texel_size = shadow_settings.cascade_texel_sizes[uint(cascade)];
    
    let normal_offset = shadow_settings.bevy_params.y * texel_size * normal;
    let depth_offset = shadow_settings.bevy_params.x * -light_direction;
    let offset_position = float4(input.world_position + normal_offset + depth_offset, 1.0);
    let clip = mul(offset_position, shadow_settings.view_proj[uint(cascade)]);
    if ((clip.w <= 0.0)) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    if ((any(ndc.xy < float2(-1.0)) || ndc.z < 0.0 || any(ndc > float3(1.0)))) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    let moving = sample_dynamic_cascade(input.world_position, normal, cascade);
    let static_vis = sample_shadow_map_bevy_castano(uv, ndc.z, cascade);
    if (shadow_settings.params.w > 1.1 && shadow_settings.params.w < 1.5) {
        return 1.0 - (1.0 - moving) * static_vis;
    }
    return min(static_vis, moving);
}


float shader_sun_sky_admission(VertexOut input, int cascade) {
if (shadow_settings.params.w > 1.5) { return 1.0; }
    let mode = shadow_settings.camera_forward.w;
    if ((mode < 0.5)) {
        return 1.0;
    }
    let clip = mul(float4(input.world_position, 1.0), shadow_settings.view_proj[uint(cascade)]);
    if ((clip.w <= 0.0)) {
        return 0.0;
    }
    let ndc = clip.xyz / clip.w;
    
    
    
    
    
    if ((any(abs(ndc.xy) > float2(1.0)))) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    let dims = int2(textureDimensions(sky_admission_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    let sky_depth = textureLoad(sky_admission_texture, pixel, cascade, 0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let clear_depth = djk_select(1.0, 0.0, bevy_mode);
    if ((abs(sky_depth - clear_depth) < 0.000001)) {
        return 0.0;
    }
    let receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let epsilon = 0.0005;
    return djk_select(
        djk_select(0.0, 1.0, sky_depth <= receiver_depth + epsilon),
        djk_select(0.0, 1.0, sky_depth >= receiver_depth - epsilon),
        bevy_mode
    );
}


float cascaded_shadow_visibility(VertexOut input, float3 normal) {
if ((!ENABLE_CASCADED_SHADOWS || camera.render_flags.x != 0u)) {
        return 1.0;
    }
    if ((shadow_settings.light_direction_enabled.w < 0.5)) {
        return 1.0;
    }
    let camera_depth = max(
        dot(
            input.world_position - camera.camera_pos_time.xyz,
            normalize(shadow_settings.camera_forward.xyz)
        ),
        0.0
    );

    let bevy_mode = shadow_settings.params.w > 0.5;
    let cascade_count = int(shadow_settings.bevy_params.w + 0.5);
    var cascade = 0;
    if ((camera_depth > shadow_settings.split_depths.x)) { cascade = 1; }
    if ((camera_depth > shadow_settings.split_depths.y)) { cascade = 2; }
    if ((camera_depth > shadow_settings.split_depths.z)) { cascade = 3; }
    if ((cascade >= cascade_count || camera_depth > shadow_settings.split_depths[uint(cascade)])) {
        return 1.0;
    }

    if ((bevy_mode)) {
        var visibility = sample_cascade_shadow_bevy(input, normal, cascade);
        let next_cascade = cascade + 1;
        if ((next_cascade < cascade_count)) {
            let this_far_bound = shadow_settings.split_depths[uint(cascade)];
            let next_near_bound = (1.0 - shadow_settings.bevy_params.z) * this_far_bound;
            if ((camera_depth >= next_near_bound)) {
                let next_visibility = sample_cascade_shadow_bevy(input, normal, next_cascade);
                visibility = lerp(
                    visibility,
                    next_visibility,
                    (camera_depth - next_near_bound) / (this_far_bound - next_near_bound)
                );
            }
        }
        let sky = shader_sun_sky_admission(input, cascade);
        if (shadow_settings.params.w > 1.1 && shadow_settings.params.w < 1.5) {
            return 1.0 - (1.0 - visibility) * sky;
        }
        return visibility * sky;
    }

    var visibility = sample_cascade_shadow_legacy(input, normal, cascade);
    if ((cascade < 2 && cascade + 1 < cascade_count)) {
        let split = shadow_settings.split_depths[uint(cascade)];
        let blend_width = max(split * 0.08, 64.0);
        let blend = smoothstep(split - blend_width, split, camera_depth);
        if ((blend > 0.0)) {
            let next_visibility = sample_cascade_shadow_legacy(input, normal, cascade + 1);
            visibility = lerp(visibility, next_visibility, blend);
        }
    }
    return visibility * shader_sun_sky_admission(input, cascade);
}


ClusterRecord cluster_for_fragment(VertexOut input) {
let width = max(lighting_settings.values.z, 1u);
    let height = max(lighting_settings.values.w, 1u);
    let tile_x = min(uint(input.clip_position.x / float(width) * float(CLUSTER_X)), CLUSTER_X - 1u);
    let tile_y = min(uint(input.clip_position.y / float(height) * float(CLUSTER_Y)), CLUSTER_Y - 1u);
    let depth = max(distance(camera.camera_pos_time.xyz, input.world_position), CLUSTER_NEAR);
    let z_fraction = clamp(
        log(depth / CLUSTER_NEAR) / log(CLUSTER_FAR / CLUSTER_NEAR),
        0.0,
        0.999999
    );
    let slice = min(uint(z_fraction * float(CLUSTER_Z)), CLUSTER_Z - 1u);
    let cluster_index = slice * CLUSTER_X * CLUSTER_Y + tile_y * CLUSTER_X + tile_x;
    return light_clusters[cluster_index];
}


float sample_local_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
if ((!ENABLE_LOCAL_SHADOWS || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5)) {
        return 1.0;
    }
    let from_light = world_position - light.position_radius.xyz;
    let radial_distance = length(from_light);
    let far_plane = max(light.position_radius.w, LOCAL_SHADOW_NEAR + 1.0);
    if ((radial_distance <= LOCAL_SHADOW_NEAR || radial_distance >= far_plane)) {
        return 1.0;
    }
    let abs_delta = abs(from_light);
    let major_distance = max(max(abs_delta.x, abs_delta.y), abs_delta.z);
    if ((major_distance <= LOCAL_SHADOW_NEAR)) {
        return 1.0;
    }
    let direction = from_light / radial_distance;
    let to_light = -direction;
    let slope = 1.0 - max(dot(normalize(receiver_normal), to_light), 0.0);
    
    
    let biased_distance=max(major_distance-(0.5+1.0*slope),LOCAL_SHADOW_NEAR);
    let depth_ref = far_plane / (far_plane - LOCAL_SHADOW_NEAR)
        - (far_plane * LOCAL_SHADOW_NEAR) / ((far_plane - LOCAL_SHADOW_NEAR) * biased_distance);
    let helper = djk_select(float3(1.0, 0.0, 0.0), float3(0.0, 1.0, 0.0), abs(direction.y) < 0.9);
    let tangent = normalize(cross(direction, helper));
    let bitangent = normalize(cross(direction, tangent));
    let spread = 1.6 / float(max(lighting_settings.local_shadows.z, 1u));
    let shadow_index = uint(light.shadow.x - 1.0);
    var visibility = 0.0;
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction + tangent * spread + bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction - tangent * spread + bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction + tangent * spread - bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction - tangent * spread - bitangent * spread, shadow_index, depth_ref);
    return visibility * 0.25;
}


float local_light_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
let stationary=sample_local_shadow_visibility(light,world_position,receiver_normal);
    if ((lighting_settings.baked_sun_debug_mode.w & 1u) == 0u) { return stationary; }
    return min(stationary,baked_local_moving_visibility(light,world_position,receiver_normal));
}


bool baked_local_moving_maybe(PointLight light, float3 position) {
if (!ENABLE_LOCAL_SHADOWS || (lighting_settings.baked_sun_debug_mode.w & 1u) == 0u || light.shadow.x < 0.5) { return false; }
    if (light.shape.x < 0.0) {
        let d=position-light.position_radius.xyz; let a=abs(d);
        var face=djk_select(1u,0u,d.x>=0.0);
        if (a.y>a.x && a.y>=a.z) { face=djk_select(3u,2u,d.y>=0.0); }
        if (a.z>a.x && a.z>a.y) { face=djk_select(5u,4u,d.z>=0.0); }
        let packed = uint(-light.shape.x - 1.0);
        if ((packed & (1u << face)) == 0u) { return false; }
        
        
        
        let octants = (packed >> 6u) & 255u;
        if (octants != 0u) {
            let octant = djk_select(0u, 1u, d.x >= 0.0)
                | djk_select(0u, 2u, d.y >= 0.0)
                | djk_select(0u, 4u, d.z >= 0.0);
            if ((octants & (1u << octant)) == 0u) { return false; }
        }
    }
    return true;
}


float baked_local_moving_visibility(PointLight light, float3 position, float3 normal) {
if (!baked_local_moving_maybe(light,position)) { return 1.0; }
    var moving=light;
    let cubes=textureNumLayers(local_shadow_texture);
    if (cubes < 16u) { return 1.0; }
    moving.shadow.x += 8.0;
    return sample_local_shadow_visibility(moving,position,normal);
}


float3 raster_glass_throughput(PointLight light, float3 receiver) {
if (((lighting_settings.feature_flags.z & 0x200u) == 0u
        || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5)) {
        return float3(1.0);
    }
    let slot_index = uint(light.shadow.x - 1.0);
    if ((slot_index >= djk_length_raster_glass_slots())) { return float3(1.0); }
    let count = min(raster_glass_slots[slot_index].header.x, 64u);
    if ((count == 0u)) { return float3(1.0); }
    let ray = receiver - light.position_radius.xyz;
    let distance = length(ray);
    if ((distance < 0.5 || distance > light.position_radius.w)) { return float3(1.0); }
    let direction = ray / distance;
    var throughput = float3(1.0);
    for (var i = 0u; i < count; i += 1u) {
        let triangle = raster_glass_slots[slot_index].triangles[i];
        let e1 = triangle.b.xyz - triangle.a.xyz;
        let e2 = triangle.c.xyz - triangle.a.xyz;
        let p = cross(direction, e2);
        let determinant = dot(e1, p);
        if ((abs(determinant) <= 0.0000001)) { continue; }
        let inv = 1.0 / determinant;
        let t = light.position_radius.xyz - triangle.a.xyz;
        let u = dot(t, p) * inv;
        if ((u < 0.00001 || u > 0.99999)) { continue; }
        let q = cross(t, e1);
        let v = dot(direction, q) * inv;
        if ((v < 0.00001 || u + v > 0.99999)) { continue; }
        let hit = dot(e2, q) * inv;
        
        
        if ((hit < 0.25 || hit > distance - 0.25)) { continue; }
        let color = triangle.color_a.rgb * (1.0 - u - v)
                  + triangle.color_b.rgb * u + triangle.color_c.rgb * v;
        throughput *= clamp(color, float3(0.0), float3(1.0));
        if ((all(throughput < float3(0.001)))) { return float3(0.0); }
    }
    return throughput;
}


float3 raster_sun_glass_throughput(float3 receiver, float3 normal) {
if (((lighting_settings.feature_flags.z & 0x200u) == 0u)) { return float3(1.0); }
    
    if ((djk_length_raster_glass_slots() <= 8u || raster_glass_slots[8u].header.x == 0u)) {
        return float3(1.0);
    }
    let toward_sun = -shadow_settings.light_direction_enabled.xyz;
    let len_sq = dot(toward_sun, toward_sun);
    if ((len_sq < 1.0e-8)) { return float3(1.0); }
    let direction = toward_sun * rsqrt(len_sq);
    let safe_normal = normal * rsqrt(max(dot(normal, normal), 1.0e-12));
    let oriented = djk_select(-safe_normal, safe_normal, dot(safe_normal, direction) >= 0.0);
    let origin = receiver + oriented * 0.5;
    var transmission = float3(1.0);
    
    for (var slot = 8u; slot < 16u; slot += 1u) {
        if ((slot >= djk_length_raster_glass_slots())) { break; }
        let count = min(raster_glass_slots[slot].header.x, 64u);
        if ((count == 0u)) { continue; }
        
        
        let bounds = raster_glass_slots[slot].triangles[0];
        let center = float3(bounds.a.w, bounds.b.w, bounds.c.w);
        let offset = center - origin;
        let projected = dot(offset, direction);
        let radius = bounds.color_a.w;
        if ((projected < -radius || dot(offset, offset) - projected * projected > radius * radius)) { continue; }
        for (var i = 0u; i < count; i += 1u) {
            let tri = raster_glass_slots[slot].triangles[i];
            let e1 = tri.b.xyz - tri.a.xyz;
            let e2 = tri.c.xyz - tri.a.xyz;
            let p = cross(direction, e2);
            let determinant = dot(e1, p);
            if ((abs(determinant) < 1e-7)) { continue; }
            let inv = 1.0 / determinant;
            let t = origin - tri.a.xyz;
            let u = dot(t, p) * inv;
            if ((u < -1e-5 || u > 1.00001)) { continue; }
            let q = cross(t, e1);
            let v = dot(direction, q) * inv;
            if ((v < -1e-5 || u + v > 1.00001)) { continue; }
            
            
            let hit = dot(e2, q) * inv;
            if ((hit < 0.25)) { continue; }
            let rgb = tri.color_a.rgb * (1.0 - u - v)
                    + tri.color_b.rgb * u + tri.color_c.rgb * v;
            transmission *= clamp(rgb, float3(0.0), float3(1.0));
            if ((all(transmission < float3(0.001)))) { return float3(0.0); }
        }
    }
    return transmission;
}


float3 sun_shadow_transmission(VertexOut input, float3 normal) {
if ((!ENABLE_CASCADED_SHADOWS)) { return float3(1.0); }
    let opaque_visibility = cascaded_shadow_visibility(input, normal);
    if ((opaque_visibility <= 0.0 || shadow_settings.params.w > 1.1 || (lighting_settings.feature_flags.z & 0x200u) == 0u)) {
        return float3(opaque_visibility);
    }
    let transmission = raster_sun_glass_throughput(input.world_position, normal);
    if (((lighting_settings.feature_flags.z & 0x400u) != 0u)) {
        return float3(opaque_visibility) * djk_select(float3(1.0), float3(1.0, 0.05, 0.8), any(transmission < float3(0.995)));
    }
    if (((lighting_settings.feature_flags.z & 0x800u) != 0u)) {
        return float3(opaque_visibility) * (float3(1.0) - transmission);
    }
    return float3(opaque_visibility) * transmission;
}


float3 local_light_shadow_rgb(PointLight light, float3 world_position, float3 receiver_normal) {
let opaque_visibility = local_light_shadow_visibility(light, world_position, receiver_normal);
    if ((opaque_visibility <= 0.0)) { return float3(0.0); }
    let transmission = raster_glass_throughput(light, world_position);
    if (((lighting_settings.feature_flags.z & 0x400u) != 0u)) {
        return djk_select(float3(1.0), float3(1.0, 0.05, 0.8),
            any(transmission < float3(0.995))) * opaque_visibility;
    }
    if (((lighting_settings.feature_flags.z & 0x800u) != 0u)) {
        return (float3(1.0) - transmission) * opaque_visibility;
    }
    return float3(opaque_visibility) * transmission;
}


float emitter_visibility(PointLight light, float3 direction_to_light) {
if ((light.shadow.w >= 0.5 && light.emitter.w > 2.5)) {
        let cone_cos = dot(normalize(light.emitter.xyz), -direction_to_light);
        let inner = clamp(light.shape.x, -1.0, 1.0);
        let outer = clamp(light.shape.y, -1.0, inner);
        if ((inner - outer <= 1.0e-5)) {
            return djk_select(0.0, 1.0, cone_cos >= inner);
        }
        return smoothstep(outer, inner, cone_cos);
    }
    if ((light.emitter.w < 0.5)) {
        return 1.0;
    }
    let facing = dot(normalize(light.emitter.xyz), -direction_to_light);
    if ((light.emitter.w > 1.5)) {
        return abs(facing);
    }
    return max(facing, 0.0);
}


bool quad_light(PointLight light) {
return light.shadow.w < -0.5 && light.emitter.w >= 0.5 && light.emitter.w < 2.5;
}


float3 quad_light_basis_x(float3 n) {
let s = djk_select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    return float3(1.0 + s * n.x * n.x * a, s * n.x * n.y * a, -s * n.x);
}


float3 quad_light_basis_y(float3 n) {
let s = djk_select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    return float3(n.x * n.y * a, s + n.y * n.y * a, -n.y);
}


float3 quad_light_edge(float3 v1, float3 v2) {
let x = dot(v1, v2);
    let y = abs(x);
    let a = 0.8543985 + (0.4965155 + 0.0145206 * y) * y;
    let b = 3.4175940 + (4.1616724 + y) * y;
    let v = a / b;
    let theta_sintheta = djk_select(0.5 * rsqrt(max(1.0 - x * x, 1.0e-7)) - v, v, x > 0.0);
    return cross(v1, v2) * theta_sintheta;
}


float3 quad_light_horizon(float3 a, float3 b, float3 n) {
let da = dot(a, n);
    let db = dot(b, n);
    return a + (b - a) * (da / (da - db));
}


float3 quad_light_clipped_edge(float3 a, float3 b, float3 n) {
let da = dot(a, n);
    let db = dot(b, n);
    if ((da <= 0.0 && db <= 0.0)) {
        return float3(0.0);
    }
    if ((da > 0.0 && db > 0.0)) {
        return quad_light_edge(normalize(a), normalize(b));
    }
    let crossing = a + (b - a) * (da / (da - db));
    if ((da > 0.0)) {
        return quad_light_edge(normalize(a), normalize(crossing));
    }
    return quad_light_edge(normalize(crossing), normalize(b));
}


float quad_light_form_factor(PointLight light, float3 p, float3 n) {
let ln = normalize(light.emitter.xyz);
    let half_y = length(light.emitter.xyz);
    let half_x = -light.shadow.w;
    let center = light.position_radius.xyz - ln * 8.0;
    if ((light.emitter.w < 1.5 && dot(p - center, ln) <= 0.0)) {
        return 0.0;
    }
    let angle = (frac(light.emitter.w) - 0.25) * (6.28318530718 / 0.2);
    let tx = quad_light_basis_x(ln) * cos(angle) + quad_light_basis_y(ln) * sin(angle);
    let ex = tx * half_x;
    let ey = cross(ln, tx) * half_y;
    let d = center - p;
    let c0 = d - ex - ey;
    let c1 = d + ex - ey;
    let c2 = d + ex + ey;
    let c3 = d - ex + ey;
    let h0 = dot(c0, n) > 0.0;
    let h1 = dot(c1, n) > 0.0;
    let h2 = dot(c2, n) > 0.0;
    let h3 = dot(c3, n) > 0.0;
    if ((!h0 && !h1 && !h2 && !h3)) {
        return 0.0;
    }
    
    
    var sum = quad_light_clipped_edge(c0, c1, n) + quad_light_clipped_edge(c1, c2, n)
        + quad_light_clipped_edge(c2, c3, n) + quad_light_clipped_edge(c3, c0, n);
    if ((!(h0 && h1 && h2 && h3))) {
        var leave = float3(0.0);
        var enter = float3(0.0);
        if ((h0 && !h1)) { leave = quad_light_horizon(c0, c1, n); }
        if ((!h0 && h1)) { enter = quad_light_horizon(c0, c1, n); }
        if ((h1 && !h2)) { leave = quad_light_horizon(c1, c2, n); }
        if ((!h1 && h2)) { enter = quad_light_horizon(c1, c2, n); }
        if ((h2 && !h3)) { leave = quad_light_horizon(c2, c3, n); }
        if ((!h2 && h3)) { enter = quad_light_horizon(c2, c3, n); }
        if ((h3 && !h0)) { leave = quad_light_horizon(c3, c0, n); }
        if ((!h3 && h0)) { enter = quad_light_horizon(c3, c0, n); }
        sum += quad_light_edge(normalize(leave), normalize(enter));
    }
    return abs(dot(sum, n));
}


float quad_light_radiance(PointLight light, float distance_to_light) {
let quarter = max(light.position_radius.w * 0.25, 16.0);
    let intensity = light.color_intensity.a * quarter * quarter * (0.75 * 0.75 * 0.35);
    let area = 4.0 * max(-light.shadow.w, 1.0) * max(length(light.emitter.xyz), 1.0);
    
    let x = distance_to_light / max(light.position_radius.w, 1.0);
    let x2 = x * x;
    let x4 = x2 * x2;
    return 3.0 * intensity / area * clamp(1.0 - x4 * x4, 0.0, 1.0);
}


bool direct_light_source_enabled(PointLight light) {
if (light.shape.w < -0.5) {return false;}
    if (light.shape.w > 0.5) { return true; }
    let is_area_light = light.emitter.w >= 0.5 && light.emitter.w < 2.5;
    if ((is_area_light)) {
        return ENABLE_AREA_LIGHTS;
    }
    if ((ENABLE_POINT_LIGHTS)) {
        
        
        if ((ENABLE_MAP_LIGHT_SIMULATION
            && (ENABLE_LEGACY_DLIGHTS || ENABLE_VERTEX_DLIGHTS)
            && light.shadow.w >= 0.5)) {
            return false;
        }
        return true;
    }
    return false;
}


bool dynamic_light_debug_enabled() {
return (lighting_settings.feature_flags.z & 0x100u) != 0u;
}


float3 runtime_dynamic_light_debug(VertexOut input) {
if ((camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return float3(0.0);
    }

    
    
    
    
    
    var result = float3(0.0);
    if ((ENABLE_VERTEX_DLIGHTS)) {
        result += input.vertex_dlight;
    }

    let cluster_sources = ENABLE_AREA_LIGHTS
        || (!ENABLE_VERTEX_DLIGHTS && !ENABLE_LEGACY_DLIGHTS
            && (ENABLE_POINT_LIGHTS));
    if ((!cluster_sources)) {
        return result;
    }

    let cluster = cluster_for_fragment(input);
    let normal = normalize(input.world_normal);
    for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        let is_area = light.emitter.w >= 0.5 && light.emitter.w < 2.5;
        
        
        
        
        
        
        let debug_source = djk_select(true, is_area, ENABLE_VERTEX_DLIGHTS || ENABLE_LEGACY_DLIGHTS);
        if ((!debug_source || !direct_light_source_enabled(light))) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if ((distance_to_light <= 0.0001 || distance_to_light >= radius)) {
            continue;
        }
        if ((quad_light(light))) {
            let form_factor = quad_light_form_factor(light, input.world_position, normal);
            if ((form_factor > 0.0)) {
                result += light.color_intensity.rgb * quad_light_radiance(light, distance_to_light) * form_factor
                    * local_light_shadow_rgb(light, input.world_position, normal);
            }
            continue;
        }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        if ((ndotl <= 0.0)) {
            continue;
        }
        let emission = emitter_visibility(light, light_direction);
        if ((emission <= 0.0)) {
            continue;
        }
        let shadow = local_light_shadow_rgb(light, input.world_position, normal);
        let attenuation = local_light_attenuation(light, distance_to_light);
        result += light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emission
            * shadow
            * ndotl
            * local_light_surface_scale(light);
    }
    return result;
}


LegacyDynamicLighting legacy_dynamic_light(VertexOut input) {
LegacyDynamicLighting result = (LegacyDynamicLighting)0;
    result.diffuse_factor = float3(0.0);
    result.wet_specular = float3(0.0);
    if ((!ENABLE_LEGACY_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return result;
    }

    let transient_start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let transient_count = min(lighting_settings.values.y - transient_start, 32u);
    if ((transient_count == 0u)) { return result; }

    
    
    
    
    
    
    
    let dlight_bits = input.legacy_dlight_bits;
    if ((dlight_bits == 0u)) { return result; }

    
    
    
    let dp_x = ddx(input.world_position);
    let dp_y = ddy(input.world_position);
    let plane_cross = cross(dp_x, dp_y);
    let plane_len_sq = dot(plane_cross, plane_cross);
    if ((plane_len_sq < 1.0e-10)) { return result; }
    var plane_normal = plane_cross * rsqrt(plane_len_sq);
    if ((dot(plane_normal, input.world_normal) < 0.0)) {
        plane_normal = -plane_normal;
    }

    for (var bit = 0u; bit < transient_count; bit += 1u) {
        if (((dlight_bits & (1u << bit)) == 0u)) { continue; }
        let light = dynamic_lights[transient_start + bit];
        if ((light.shadow.w < 0.5)) { continue; }

        let radius = max(light.position_radius.w, 1.0);
        let radius_sq = radius * radius;
        let delta = light.position_radius.xyz - input.world_position;
        if ((light.shadow.y < 0.0)) {
            let distance = length(delta);
            if ((distance > 1.0e-5)) {
                let ndotl = max(dot(normalize(input.world_normal), delta / distance), 0.0);
                result.diffuse_factor += light.color_intensity.rgb * light.color_intensity.a
                    * local_light_attenuation(light, distance) * ndotl * local_light_surface_scale(light);
            }
            continue;
        }
        let plane_distance = dot(plane_normal, delta);
        if ((plane_distance <= 0.0 || plane_distance >= radius)) { continue; }

        let projected_radius_sq = max(radius_sq - plane_distance * plane_distance, 1.0e-4);
        let planar_distance_sq = max(dot(delta, delta) - plane_distance * plane_distance, 0.0);
        let radial_sq = planar_distance_sq / projected_radius_sq;
        if ((radial_sq >= 1.0)) { continue; }
        let x = 1.0 - radial_sq;
        let blob = x * x * (3.0 - 2.0 * x);
        let plane_modulate = max(1.0 - (plane_distance * plane_distance) / radius_sq, 0.0);
        let distance_to_light = length(delta);
        if ((distance_to_light <= 1.0e-5)) { continue; }
        let emission_visibility = emitter_visibility(light, delta / distance_to_light);
        if ((emission_visibility <= 0.0)) { continue; }
        result.diffuse_factor += light.color_intensity.rgb
            * light.color_intensity.a
            * plane_modulate
            * blob
            * emission_visibility
            * 0.225;
    }
    return result;
}


float openjk_dlight_fallback_texel(int2 coord) {
let x = float(clamp(coord.x, 0, 15));
    let y = float(clamp(coord.y, 0, 15));
    let dx = 7.5 - x;
    let dy = 7.5 - y;
    let distance_sq = max(dx * dx + dy * dy, 1.0e-6);
    var value = 4000.0 / distance_sq;
    if ((value > 255.0)) {
        value = 255.0;
    } else if ((value < 75.0)) {
        value = 0.0;
    }
    return value * (1.0 / 255.0);
}


float sample_openjk_dlight_fallback(float2 uv) {
let clamped_uv = clamp(uv, float2(0.0), float2(1.0));
    
    
    
    let texel = clamped_uv * 16.0 - float2(0.5);
    let base = int2(int(floor(texel.x)), int(floor(texel.y)));
    let frac_part = frac(texel);
    let a = openjk_dlight_fallback_texel(base);
    let b = openjk_dlight_fallback_texel(base + int2(1, 0));
    let c = openjk_dlight_fallback_texel(base + int2(0, 1));
    let d = openjk_dlight_fallback_texel(base + int2(1, 1));
    return lerp(lerp(a, b, frac_part.x), lerp(c, d, frac_part.x), frac_part.y);
}


float3 openjk_projected_dlight_contribution(VertexOut input) {
if ((!ENABLE_LEGACY_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return float3(0.0);
    }

    let transient_start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let transient_count = min(lighting_settings.values.y - transient_start, 32u);
    let dlight_bits = input.legacy_dlight_bits;
    if ((transient_count == 0u || dlight_bits == 0u)) {
        return float3(0.0);
    }

    
    
    
    
    let dp_x = ddx(input.world_position);
    let dp_y = ddy(input.world_position);
    let plane_cross = cross(dp_x, dp_y);
    let plane_len_sq = dot(plane_cross, plane_cross);
    if ((plane_len_sq < 1.0e-10)) {
        return float3(0.0);
    }
    var plane_normal = plane_cross * rsqrt(plane_len_sq);
    if ((dot(plane_normal, input.world_normal) < 0.0)) {
        plane_normal = -plane_normal;
    }

    
    
    
    
    let diffuse = base_texel_linear(textureSample(base_texture, base_sampler, input.uv)).rgb;
    var contribution = float3(0.0);

    for (var bit = 0u; bit < transient_count; bit += 1u) {
        if (((dlight_bits & (1u << bit)) == 0u)) {
            continue;
        }
        let light = dynamic_lights[transient_start + bit];
        if ((light.shadow.w < 0.5)) {
            continue;
        }

        let radius = max(light.position_radius.w, 1.0);
        let radius_sq = radius * radius;
        let to_light = light.position_radius.xyz - input.world_position;
        if ((light.shadow.y < 0.0)) {
            let distance = length(to_light);
            if ((distance > 1.0e-5)) {
                let ndotl = max(dot(normalize(input.world_normal), to_light / distance), 0.0);
                contribution += diffuse * light.color_intensity.rgb * light.color_intensity.a
                    * local_light_attenuation(light, distance) * ndotl * local_light_surface_scale(light);
            }
            continue;
        }
        let plane_distance = dot(plane_normal, to_light);
        
        if ((plane_distance <= 0.0 || plane_distance >= radius)) {
            continue;
        }

        let projected_radius_sq = radius_sq - plane_distance * plane_distance;
        if ((projected_radius_sq <= 1.0e-6)) {
            continue;
        }
        let planar = to_light - plane_normal * plane_distance;
        let planar_distance = length(planar);
        let projected_radius = sqrt(projected_radius_sq);
        if ((planar_distance >= projected_radius)) {
            continue;
        }

        
        
        
        let projected_texel_radius = 0.5 * planar_distance / projected_radius;
        let dlight_image = sample_openjk_dlight_fallback(
            float2(0.5 + projected_texel_radius, 0.5)
        );
        if ((dlight_image <= 0.0)) {
            continue;
        }

        let plane_modulate = 1.0 - (plane_distance * plane_distance) / radius_sq;
        let distance_to_light = length(to_light);
        if ((distance_to_light <= 1.0e-5)) { continue; }
        let emission_visibility = emitter_visibility(light, to_light / distance_to_light);
        if ((emission_visibility <= 0.0)) { continue; }
        
        
        
        contribution += diffuse
            * light.color_intensity.rgb
            * light.color_intensity.a
            * plane_modulate
            * dlight_image
            * emission_visibility
            * 0.225;
    }
    return contribution;
}


LegacyDynamicLighting clustered_dynamic_light_legacy(VertexOut input, WeatherSurfaceResponse weather) {
LegacyDynamicLighting result = (LegacyDynamicLighting)0;
    result.diffuse_factor = float3(0.0);
    result.wet_specular = float3(0.0);
    if ((!(ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return result;
    }
    if (baked_local_receiver(input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001))) { return result; }
    let cluster = cluster_for_fragment(input);
    let normal = normalize(input.world_normal);
    let specular_normal = weather_reflection_normal(normal, weather);
    let view_direction = normalize(camera.camera_pos_time.xyz - input.world_position);
    for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        let already_baked=local_light_already_baked(light,input);
        if (already_baked && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001))) { continue; }
        if ((!direct_light_source_enabled(light))) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if ((distance_to_light >= radius || distance_to_light <= 0.0001)) {
            continue;
        }
        let light_direction = delta / distance_to_light;
        if ((quad_light(light))) {
            
            let form_factor = quad_light_form_factor(light, input.world_position, normal);
            if ((form_factor <= 0.0)) {
                continue;
            }
            let energy = light.color_intensity.rgb * quad_light_radiance(light, distance_to_light) * form_factor
                * local_light_shadow_rgb(light, input.world_position, normal);
            result.diffuse_factor += djk_select(energy, float3(0.0), already_baked);
            if ((ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001))) {
                result.wet_specular += energy
                    * weather_light_specular(specular_normal, view_direction, light_direction, weather);
            }
            continue;
        }
        let ndotl = max(dot(normal, light_direction), 0.0);
        let emission_visibility = emitter_visibility(light, light_direction);
        
        
        if ((emission_visibility <= 0.0)) {
            continue;
        }
        var energy = float3(0.0);
        if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if ((!q3map_fast_contribution_visible(light_scalar))) {
                continue;
            }
            let shadow_visibility = local_light_shadow_rgb(light, input.world_position, normal);
            energy = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            result.diffuse_factor += energy;
        } else {
            
            
            if ((ndotl <= 0.0)) {
                continue;
            }
            let shadow_visibility = local_light_shadow_rgb(light, input.world_position, normal);
            let attenuation = local_light_attenuation(light, distance_to_light);
            energy = light.color_intensity.rgb
                * light.color_intensity.a
                * attenuation
                * emission_visibility
                * shadow_visibility;
            result.diffuse_factor += djk_select(energy * ndotl * local_light_surface_scale(light),float3(0.0),already_baked);
        }
        if ((ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001) && ndotl > 0.0)) {
            result.wet_specular += energy
                * weather_light_specular(specular_normal, view_direction, light_direction, weather);
        }
    }
    return result;
}


float distribution_ggx(float3 n, float3 h, float roughness) {
let a = roughness * roughness;
    let a2 = a * a;
    let ndoth = max(dot(n, h), 0.0);
    let ndoth2 = ndoth * ndoth;
    let denominator = ndoth2 * (a2 - 1.0) + 1.0;
    return a2 / max(3.14159265359 * denominator * denominator, 1e-5);
}


float geometry_schlick_ggx(float ndotv, float roughness) {
let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return ndotv / max(ndotv * (1.0 - k) + k, 1e-5);
}


float geometry_smith(float3 n, float3 v, float3 l, float roughness) {
return geometry_schlick_ggx(max(dot(n, v), 0.0), roughness)
        * geometry_schlick_ggx(max(dot(n, l), 0.0), roughness);
}


float3 fresnel_schlick(float cos_theta, float3 f0) {
let x = clamp(1.0 - cos_theta, 0.0, 1.0);
    let x2 = x * x;
    return f0 + (float3(1.0) - f0) * (x2 * x2 * x);
}


float4 companion_sample_roughness(float2 uv) {
if ((PBR_COMPANION_SAMPLER)) { return textureSample(roughness_texture, pbr_sampler, uv); }
    return textureSample(roughness_texture, base_sampler, uv);
}


float4 companion_sample_metallic(float2 uv) {
if ((PBR_COMPANION_SAMPLER)) { return textureSample(metallic_texture, pbr_sampler, uv); }
    return textureSample(metallic_texture, base_sampler, uv);
}


float4 companion_sample_specular(float2 uv) {
if ((PBR_COMPANION_SAMPLER)) { return textureSample(specular_texture, pbr_sampler, uv); }
    return textureSample(specular_texture, base_sampler, uv);
}


PbrMaterialSample sample_pbr_material(float2 uv) {
PbrMaterialSample result = (PbrMaterialSample)0;
    result.roughness = 0.65;
    result.metallic = 0.0;
    result.ao = 1.0;
    result.dielectric_f0 = float3(0.04);
    result.specular_scale = 1.0;

    let packed_rmo = (material_flags() & MATERIAL_FLAG_PACKED_RMO) != 0u;
    if ((packed_rmo && (material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) != 0u)) {
        
        
        
        let rmo = companion_sample_roughness(uv);
        result.roughness = rmo.r;
        result.metallic = rmo.g;
        result.ao = rmo.b;
        if (((material_flags() & MATERIAL_FLAG_RMO_SPECULAR_ALPHA) != 0u)) {
            result.specular_scale = rmo.a;
        }
    } else {
        if (((material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) != 0u)) {
            result.roughness = companion_sample_roughness(uv).r;
        }
        if (((material_flags() & MATERIAL_FLAG_METALLIC_MAP) != 0u)) {
            result.metallic = companion_sample_metallic(uv).r;
        }
    }

    if (((material_flags() & MATERIAL_FLAG_SPECULAR_MAP) != 0u)) {
        let specular = companion_sample_specular(uv);
        result.dielectric_f0 = clamp(specular.rgb, float3(0.0), float3(1.0));
        
        
        if (((material_flags() & MATERIAL_FLAG_ROUGHNESS_MAP) == 0u)) {
            result.roughness = 1.0 - specular.a;
        }
    }

    if ((material.pbr_params0.z >= 0.0)) {
        result.roughness = material.pbr_params0.z;
    }
    if ((material.pbr_params1.w > 0.5)) {
        result.dielectric_f0 = clamp(material.pbr_params1.xyz, float3(0.0), float3(1.0));
    }

    
    
    result.roughness = clamp(result.roughness, 0.02, 1.0);
    result.metallic = clamp(result.metallic, 0.0, 1.0);
    result.ao = clamp(result.ao, 0.0, 1.0);
    return result;
}


PbrSurface default_pbr_surface(VertexOut input, float3 albedo, WeatherSurfaceResponse weather) {
PbrSurface result = (PbrSurface)0;
    let geometric = normalize(input.world_normal);
    result.geometric_n = geometric;
    result.n = geometric;
    result.specular_n = weather_reflection_normal(geometric, weather);
    result.v = normalize(camera.camera_pos_time.xyz - input.world_position);
    result.roughness = weather_wet_roughness(0.65, weather);
    result.metallic = 0.0;
    result.ao = 1.0;
    result.f0 = float3(0.04);
    result.baked_f0 = result.f0;
    return result;
}


PbrSurface evaluate_pbr_surface(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame) {
var result = default_pbr_surface(input, albedo, weather);
    result.n = cotangent_normal(input, uv, shared_frame);
    result.specular_n = weather_reflection_normal(result.n, weather);
    let pbr = sample_pbr_material(uv);
    result.roughness = weather_wet_roughness(pbr.roughness, weather);
    result.metallic = pbr.metallic;
    result.ao = pbr.ao;
    result.f0 = lerp(pbr.dielectric_f0, albedo, pbr.metallic) * pbr.specular_scale;
    result.baked_f0 = result.f0;
    if ((pbr_settings.values.w != 0u)) {
        result.baked_f0 = lerp(pbr.dielectric_f0, legacy_rgb_encode(albedo), pbr.metallic) * pbr.specular_scale;
    }
    return result;
}


PbrSurface pbr_surface_for_path(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
if ((PBR_SHARED_MATERIAL_EVAL ||
        (ENABLE_SURFACE_DEFORMATION && ninja_snow_receiver_active(input.shell_kind, material_flags_w(), material_tc_gen(), material_flags())))) {
        return shared_surface;
    }
    return evaluate_pbr_surface(input, albedo, uv, weather, shared_frame);
}


float3 reflection_probe_specular(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface, float3 lighting) {
if ((!ENABLE_PBR || (lighting_settings.feature_flags.w & 256u) == 0u || (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) == 0u)) {
        return float3(0.0);
    }
    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    
    
    let offset = (input.world_position - material.reflection_probe.xyz) / max(material.reflection_probe.w, 1.0);
    let reflection = reflect(-surface.v, surface.specular_n) + offset;
    let jka_reflection = float3(reflection.x, -reflection.z, reflection.y);
    let lod = surface.roughness * float(min(max(textureNumLevels(reflection_probe_texture), 1u) - 1u, 6u));
    let environment = textureSampleLevel(reflection_probe_texture, reflection_probe_sampler, jka_reflection, lod);
    let light_luma = dot(lighting, float3(0.2126, 0.7152, 0.0722));
    let light_scale = clamp(light_luma / max(environment.a, 0.0001), 0.0, 1.0);
    let nv = clamp(abs(dot(surface.specular_n, surface.v)) + 1e-5, 0.0, 1.0);
    let dfg = textureSampleLevel(environment_brdf, reflection_probe_sampler, float2(surface.roughness, nv), 0.0).rg;
    return environment.rgb * light_scale * (surface.f0 * surface.ao * dfg.x + float3(dfg.y));
}


float3 rend2_baked_color(float3 albedo, float3 illumination, float3 diffuse_factor, float3 specular, bool legacy) {
if ((legacy)) {
        return legacy_rgb_decode(legacy_rgb_encode(albedo) * legacy_rgb_encode(illumination) * diffuse_factor + specular);
    }
    return albedo * illumination * diffuse_factor + specular;
}


float3 rend2_baked_light_factors(float geometric_ndotl, float mapped_ndotl) {
let direct_scale = 1.0 / max(geometric_ndotl, 0.25);
    let ambient_share = max(1.0 - geometric_ndotl * direct_scale, 0.0);
    return float3(direct_scale, ambient_share, mapped_ndotl * direct_scale + ambient_share);
}


float rend2_baked_specular_lobe(float roughness, float nh, float nv, float nl) {
let a2 = roughness * roughness;
    let d = (nh * a2 - nh) * nh + 1.0;
    let visibility = 0.5 / max(
        nl * (nv * (1.0 - roughness) + roughness)
        + nv * (nl * (1.0 - roughness) + roughness), 1e-6);
    return a2 * visibility * nl / max(d * d, 1e-8);
}


StaticPbrLighting static_baked_pbr(VertexOut input, float3 albedo, float2 uv, float3 lightmap_color, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
StaticPbrLighting result = (StaticPbrLighting)0;
    result.diffuse_factor = float3(1.0);
    result.specular = float3(0.0);
    result.ibl_radiance = lightmap_color;
    if ((!ENABLE_PBR || !ENABLE_DELUXE)) {
        return result;
    }

    
    
    let geometric_n = normalize(input.world_normal);
    var l = geometric_n;
    let deluxe_sample = textureSample(deluxemap_texture, lightmap_sampler, input.lightmap_uv);
    let jka_direction = deluxe_sample.rgb * 2.0 - float3(1.0);
    let renderer_direction = float3(jka_direction.x, jka_direction.z, -jka_direction.y);
    let compiled_deluxe = pbr_settings.deluxe.x > 0.5 && deluxe_sample.a > 0.5 && dot(renderer_direction, renderer_direction) >= 1e-5;
    if ((compiled_deluxe)) {
        l = normalize(renderer_direction);
    } else if ((static_lightgrid.origin_enabled.w > 0.5)) {
        if ((PBR_VERTEX_LIGHTGRID)) {
            
            
            let interpolated_direction = input.pbr_lightgrid_direction.rgb;
            if ((input.pbr_lightgrid_direction.a > 0.0
                && dot(interpolated_direction, interpolated_direction) > 1e-5)) {
                l = normalize(interpolated_direction);
            }
        } else {
            
            let jka_position = float3(input.world_position.x, -input.world_position.z, input.world_position.y);
            let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
                static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
            let encoded_direction = textureSample(static_lightgrid_direction, static_lightgrid_sampler, uvw);
            if ((encoded_direction.a > 0.0)) {
                l = pbr_lightgrid_direction(encoded_direction.rgb, geometric_n);
            }
        }
    }

    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    return evaluate_baked_pbr_value(result, surface, l, lightmap_color,
        clamp(pbr_settings.deluxe.y, 0.0, 1.0), ENABLE_DELUXE_SPECULAR,
        pbr_settings.values.w != 0u);
}


StaticPbrLighting evaluate_baked_pbr_value(StaticPbrLighting initial, PbrSurface surface, float3 l, float3 lightmap_color, float deluxe_specular_scale, bool enable_specular, bool legacy) {
var result = initial;
    let factors = rend2_baked_light_factors(max(dot(surface.geometric_n, l), 0.0), max(dot(surface.n, l), 0.0));
    result.diffuse_factor = float3(factors.z * (1.0 - surface.metallic) * lerp(1.0, surface.ao, factors.y));
    result.ibl_radiance = lightmap_color * (factors.x * 3.14159265359 + factors.y * surface.ao);

    if ((enable_specular && deluxe_specular_scale > 0.0)) {
        let n = surface.specular_n;
        let v = surface.v;
        let ndotl = max(dot(n, l), 0.0);
        let ndotv = abs(dot(n, v)) + 1e-5;
        let half_vector = v + l;
        if ((ndotl > 0.0 && dot(half_vector, half_vector) > 1e-8)) {
            let h = normalize(half_vector);
            let lobe = rend2_baked_specular_lobe(surface.roughness, max(dot(n, h), 0.0), ndotv, ndotl);
            let f = fresnel_schlick(max(dot(h, v), 0.0), djk_select(surface.f0, surface.baked_f0, legacy));
            let radiance = djk_select(lightmap_color, legacy_rgb_encode(lightmap_color), legacy);
            result.specular = f * radiance * factors.x * lobe * deluxe_specular_scale;
        }
    }
    return result;
}


BevyIrradianceVolumeSample bevy_irradiance_volume_light(float3 world_position, float3 N) {
BevyIrradianceVolumeSample result = (BevyIrradianceVolumeSample)0;
    result.irradiance = float3(0.0);
    result.weight = 0.0;
    if ((!ENABLE_IRRADIANCE_VOLUME || irradiance_volume_info.volume_enabled_pad.x < 0.5)) {
        return result;
    }

    
    
    let probe_space_pos = (mul(float4(world_position, 1.0), irradiance_volume_info.light_from_world)).xyz;
    let falloff = max(irradiance_volume_info.falloff_intensity.xyz, float3(0.0001));
    let axis_weights = clamp(
        (float3(1.0) - 2.0 * abs(probe_space_pos)) / (2.0 * falloff),
        float3(0.0),
        float3(1.0)
    );
    let weight = min(min(axis_weights.x, axis_weights.y), axis_weights.z);
    if ((weight == 0.0)) {
        return result;
    }

    
    
    let atlas_resolution = float3(textureDimensions(irradiance_volume));
    let resolution = atlas_resolution / float3(1.0, 2.0, 3.0);
    
    
    let stp = clamp(
        (probe_space_pos + float3(0.5)) * resolution,
        float3(0.5),
        resolution - float3(0.5)
    );
    let uvw = stp / atlas_resolution;
    let normal = normalize(N);
    let neg_offset = djk_select(float3(0.0), float3(0.5), normal < float3(0.0));
    let uvw_x = uvw + float3(0.0, neg_offset.x, 0.0);
    let uvw_y = uvw + float3(0.0, neg_offset.y, 1.0 / 3.0);
    let uvw_z = uvw + float3(0.0, neg_offset.z, 2.0 / 3.0);
    let rgb_x = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_x, 0.0).rgb;
    let rgb_y = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_y, 0.0).rgb;
    let rgb_z = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_z, 0.0).rgb;
    let NN = normal * normal;

    
    
    
    
    let weighted = (rgb_x * NN.x + rgb_y * NN.y + rgb_z * NN.z)
        * irradiance_volume_info.falloff_intensity.w * weight;
    result.irradiance = weighted / weight;
    result.weight = weight;
    return result;
}



float3x3 rnm_frame(float3 n) {
let reference = djk_select(float3(0.0, 0.0, 1.0), float3(1.0, 0.0, 0.0), abs(n.z) > 0.9);
    let t = normalize(cross(reference, n));
    return float3x3(t, cross(n, t), n);
}



float3 cached_world_layer(float2 uv, uint layer) {
    let grid = cached_world_grid();
    if (grid.x == 0u) { return float3(0.0); }
    let slot = layer;
    let dims = int2(grid.yz);
    let stride = (dims + 127) / 128 * 128;
    let origin = int2(int(slot % grid.x), int(slot / grid.x)) * stride;
    let at = uv * float2(dims) - 0.5;
    let p = int2(floor(at)); let f = frac(at);
    let a = textureLoad(cached_world_atlas, origin + clamp(p, int2(0), dims - 1), 0, 0);
    let b = textureLoad(cached_world_atlas, origin + clamp(p + int2(1, 0), int2(0), dims - 1), 0, 0);
    let c = textureLoad(cached_world_atlas, origin + clamp(p + int2(0, 1), int2(0), dims - 1), 0, 0);
    let d = textureLoad(cached_world_atlas, origin + clamp(p + int2(1, 1), int2(0), dims - 1), 0, 0);
    let w=float4((1.0-f.x)*(1.0-f.y),f.x*(1.0-f.y),(1.0-f.x)*f.y,f.x*f.y)*float4(a.a,b.a,c.a,d.a);
    let total=dot(w,float4(1.0));
    return max((a.rgb*w.x+b.rgb*w.y+c.rgb*w.z+d.rgb*w.w)/max(total,1e-6),float3(0.0));
}
uint cached_world_debug_mode() { return (lighting_settings.baked_sun_debug_mode.w >> 16u) & 3u; }
float3 cached_world_debug_coverage(VertexOut input) {
    let grid = cached_world_grid();
    if (grid.x == 0u) return float3(1.0, 0.8, 0.0);
    let uv = input.lightmap_uv;
    if (!lightmapped_shadow_receiver(input) || any(uv < float2(0.0)) || any(uv > float2(1.0))) return float3(1.0, 0.0, 1.0);
    let lm = cached_world_uv(uv);
    if (any(lm < float2(0.0)) || any(lm > float2(1.0))) return float3(1.0, 0.0, 1.0);
    let dims = int2(grid.yz);
    let p = clamp(int2(lm * float2(dims)), int2(0), dims - 1);
    let covered = textureLoad(cached_world_atlas, p, 0, 0).a > 0.0;
    return covered ? float3(0.0, 1.0, 0.0) : float3(1.0, 0.0, 0.0);
}
float3 cached_world_indirect(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
    let original_lm = input.lightmap_uv;
    if ((!ENABLE_CACHED_WORLD_GI || cached_world_grid().x == 0u || camera.render_flags.x != 0u
        || any(original_lm < float2(0.0)) || any(original_lm > float2(1.0)) || !lightmapped_shadow_receiver(input))) {
        return float3(0.0);
    }
    let lm=cached_world_uv(original_lm);
    if (any(lm<float2(0.0)) || any(lm>float2(1.0))) return float3(0.0);
    var incoming = cached_world_layer(lm, 0u);
    if (cached_world_debug_mode() == 2u) return incoming;
    var diffuse_weight = 1.0;
    var ambient_occlusion = 1.0;
    if ((ENABLE_PBR)) {
        let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
        if (((material_flags() & (MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP)) != 0u)) {
            diffuse_weight = 1.0 - surface.metallic; ambient_occlusion = surface.ao;
        }
        if (((material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u)) {
            let frame = rnm_frame(normalize(input.world_normal));
            var dp = float3(saturate(dot(surface.n, mul(RNM_BASIS[0], frame))),
                saturate(dot(surface.n, mul(RNM_BASIS[1], frame))), saturate(dot(surface.n, mul(RNM_BASIS[2], frame))));
            dp *= dp;
            let sum = dp.x + dp.y + dp.z;
            if ((sum > 1e-5)) {
                incoming = (dp.x * cached_world_layer(lm,1u) + dp.y * cached_world_layer(lm,2u) + dp.z * cached_world_layer(lm,3u)) / sum;
            }
        }
    }
    return incoming * albedo * diffuse_weight * ambient_occlusion * (lighting_settings.original_sun_shadow_params.w / 3.141592653589793);
}

float3 rnm_layer(float2 uv, int layer) {
int2 dims = int2(textureDimensions(gi_atlas_texture));
    int2 origin = int2(0);
    int slice = layer;
    let grid = uint4(voxel_gi.inv_cell);
    if (voxel_gi.origin_enabled.w > 2.5 && voxel_gi.origin_enabled.w < 3.5 && grid.x != 0u) {
        let page = material.wave_funcs.w;
        if (page == 0u || page > grid.w || all(dims == int2(1))) { return float3(0.0); }
        let slot = (page - 1u) * 4u + uint(layer);
        dims = int2(grid.yz);
        let stride = (dims + 127) / 128 * 128;
        origin = int2(int(slot % grid.x), int(slot / grid.x)) * stride;
        slice = 0;
    }
    let at = uv * float2(dims) - 0.5;
    let p = int2(floor(at)); let f = frac(at);
    let a = textureLoad(gi_atlas_texture, origin + clamp(p, int2(0), dims - 1), slice, 0).rgb;
    let b = textureLoad(gi_atlas_texture, origin + clamp(p + int2(1, 0), int2(0), dims - 1), slice, 0).rgb;
    let c = textureLoad(gi_atlas_texture, origin + clamp(p + int2(0, 1), int2(0), dims - 1), slice, 0).rgb;
    let d = textureLoad(gi_atlas_texture, origin + clamp(p + int2(1, 1), int2(0), dims - 1), slice, 0).rgb;
    return max(lerp(lerp(a, b, f.x), lerp(c, d, f.x), f.y), float3(0.0));
}


float3 surfel_atlas_layer(float2 uv) {
let atlas_grid = uint4(voxel_gi.inv_cell);
    if ((atlas_grid.x == 0u)) { return rnm_layer(uv, 0); }
    let page_plus_one = material.wave_funcs.w;
    if ((page_plus_one == 0u || page_plus_one > atlas_grid.w)) { return float3(0.0); }
    let page = page_plus_one - 1u;
    let tile = int2(atlas_grid.yz);
    let origin = int2(int(page % atlas_grid.x), int(page / atlas_grid.x)) * tile;
    let at = uv * float2(tile) - 0.5;
    let p = int2(floor(at)); let f = frac(at);
    let a = textureLoad(gi_atlas_texture, origin + clamp(p, int2(0), tile - 1), 0, 0).rgb;
    let b = textureLoad(gi_atlas_texture, origin + clamp(p + int2(1, 0), int2(0), tile - 1), 0, 0).rgb;
    let c = textureLoad(gi_atlas_texture, origin + clamp(p + int2(0, 1), int2(0), tile - 1), 0, 0).rgb;
    let d = textureLoad(gi_atlas_texture, origin + clamp(p + int2(1, 1), int2(0), tile - 1), 0, 0).rgb;
    return max(lerp(lerp(a,b,f.x),lerp(c,d,f.x),f.y),float3(0.0));
}


float4 rc_probe_irradiance(float3 position, float3 n) {
if ((voxel_gi.bounds_strength.y < 1.5)) { return float4(0.0); }
    let dims = float3(textureDimensions(voxel_gi_point));
    let lanes = voxel_gi.bounds_strength.z > 1.5 ? 2.0 : 1.0;
    let res = float3(dims.x / lanes, dims.y, dims.z / 6.0);
    
    let cell = (position + n * 8.0 - voxel_gi.origin_enabled.xyz) / voxel_gi.bounds_strength.x + 0.5;
    let stp = clamp(cell, float3(0.5), res - float3(0.5));
    let nn = n * n;
    let fx = djk_select(0.0, 1.0, n.x < 0.0);
    let fy = djk_select(2.0, 3.0, n.y < 0.0);
    let fz = djk_select(4.0, 5.0, n.z < 0.0);
    let sx = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fx * res.z) / dims, 0.0);
    let sy = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fy * res.z) / dims, 0.0);
    let sz = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fz * res.z) / dims, 0.0);
    let first = sx * nn.x + sy * nn.y + sz * nn.z;
    if (lanes < 1.5) return first;
    let offset = float3(0.5, 0.0, 0.0);
    let dx = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fx * res.z) / dims + offset, 0.0);
    let dy = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fy * res.z) / dims + offset, 0.0);
    let dz = textureSampleLevel(voxel_gi_point, static_lightgrid_sampler, float3(stp.xy, stp.z + fz * res.z) / dims + offset, 0.0);
    let second = dx * nn.x + dy * nn.y + dz * nn.z;
    let sum = (first.a > 0.05 ? first.rgb / max(first.a, 0.05) : float3(0.0))
        + (second.a > 0.05 ? second.rgb / max(second.a, 0.05) : float3(0.0));
    return float4(sum, max(first.a, second.a) > 0.05 ? 1.0 : 0.0);
}


bool rc_probe_covers(VertexOut input) {
return rc_probe_irradiance(input.world_position, normalize(input.world_normal)).a > 0.05;
}


bool rc_receiver_covered(VertexOut input) {
if ((!ENABLE_VOXEL_GI || camera.render_flags.x != 0u || voxel_gi.origin_enabled.w < 0.5)) {
        return false;
    }
    if ((voxel_gi.origin_enabled.w > 4.5)) {
        let c = input.sky_dir_ao.xyz;
        let dims = float3(textureDimensions(voxel_gi_point));
        let page = round(c.z);
        return !(page < 1.0 || page > dims.z || abs(c.z - page) > 0.001 || input.ocean_vertex > 0.0 || input.shell_kind != 0u
            || any(c.xy < float2(0.0)) || any(c.xy > dims.xy));
    }
    if ((voxel_gi.origin_enabled.w > 3.5)) {
        if (voxel_gi.bounds_strength.z < 0.0) return false;
        let lm = input.lightmap_uv;
        let atlas = !(any(lm < float2(0.0)) || any(lm > float2(1.0))
            || all(textureDimensions(gi_atlas_texture) == uint2(1u))
            || !lightmapped_shadow_receiver(input));
        return atlas || (input.ocean_vertex <= 0.0 && input.shell_kind == 0u && rc_probe_covers(input));
    }
    return voxel_gi.origin_enabled.w > 1.5;
}


float3 voxel_probe_indirect(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
if ((!ENABLE_VOXEL_GI
        || camera.render_flags.x != 0u
        || voxel_gi.origin_enabled.w < 0.5)) {
        return float3(0.0);
    }

    var n = normalize(input.world_normal);
    var diffuse_weight = 1.0;
    var ambient_occlusion = 1.0;
    if ((ENABLE_PBR)) {
        let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
        n = surface.n;
        if (((material_flags() & (MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP)) != 0u)) {
            diffuse_weight = 1.0 - surface.metallic;
            ambient_occlusion = surface.ao;
        }
    }
    
    
    
    
    if ((voxel_gi.origin_enabled.w > 4.5)) {
        let c=input.sky_dir_ao.xyz;
        let dims=float3(textureDimensions(voxel_gi_point));
        let page=round(c.z);
        if ((page<1.0 || page>dims.z || abs(c.z-page)>0.001 || input.ocean_vertex>0.0 || input.shell_kind!=0u
            || any(c.xy<float2(0.0)) || any(c.xy>dims.xy))) {return float3(0.0);}
        let coord=float3(c.xy/dims.xy,(page-0.5)/dims.z);
        let incoming=max(textureSampleLevel(voxel_gi_point,static_lightgrid_sampler,coord,0.0).rgb,float3(0.0));
        return incoming*albedo*diffuse_weight*ambient_occlusion*(voxel_gi.bounds_strength.w/3.141592653589793);
    }
    
    
    
    if ((voxel_gi.origin_enabled.w > 3.5)) {
        let lm = input.lightmap_uv;
        if ((any(lm < float2(0.0)) || any(lm > float2(1.0))
            || all(textureDimensions(gi_atlas_texture)==uint2(1u))
            || !lightmapped_shadow_receiver(input))) {
            
            
            if ((input.ocean_vertex > 0.0 || input.shell_kind != 0u)) { return float3(0.0); }
            let probe = rc_probe_irradiance(input.world_position, n);
            if ((probe.a <= 0.05)) { return float3(0.0); }
            return probe.rgb / probe.a * albedo * diffuse_weight * ambient_occlusion
                * (voxel_gi.bounds_strength.w / 3.141592653589793);
        }
        return surfel_atlas_layer(lm) * albedo * diffuse_weight * ambient_occlusion
            * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }
    
    
    
    
    
    
    if ((voxel_gi.origin_enabled.w > 2.5)) {
        let lm = input.lightmap_uv;
        if (lm.x < 0.0 || all(textureDimensions(gi_atlas_texture) == uint2(1u))) { return float3(0.0); }
        var incoming = rnm_layer(lm, 0);
        if ((ENABLE_PBR && (material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u)) {
            let frame = rnm_frame(normalize(input.world_normal));
            var dp = float3(saturate(dot(n, mul(RNM_BASIS[0], frame))),
                saturate(dot(n, mul(RNM_BASIS[1], frame))), saturate(dot(n, mul(RNM_BASIS[2], frame))));
            dp *= dp;
            let sum = dp.x + dp.y + dp.z;
            if ((sum > 1e-5)) {
                incoming = (dp.x * rnm_layer(lm, 1) + dp.y * rnm_layer(lm, 2) + dp.z * rnm_layer(lm, 3)) / sum;
            }
        }
        return incoming * albedo * diffuse_weight * ambient_occlusion * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }
    
    
    
    if ((voxel_gi.origin_enabled.w > 1.5)) {
        let size = textureDimensions(voxel_gi_point);
        let pixel = uint2(input.clip_position.xy);
        if ((any(pixel >= size.xy))) { return float3(0.0); }
        let coord = int3(int2(pixel), 0);
        let relative = textureLoad(voxel_gi_area, coord, 0);
        let current = input.world_position - camera.camera_pos_time.xyz;
        
        if ((relative.w < 0.5 || distance(relative.xyz, current) > max(1.0, length(current) * 0.002))) {
            return float3(0.0);
        }
        let incoming = max(textureLoad(voxel_gi_point, coord, 0).rgb, float3(0.0));
        return incoming * albedo * diffuse_weight * ambient_occlusion * (voxel_gi.bounds_strength.w / 3.141592653589793);
    }
    return float3(0.0);
}


float3 clustered_dynamic_light_pbr(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
if ((!(ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return float3(0.0);
    }
    if (baked_local_receiver(input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !dynamic_light_debug_enabled()) {
        return float3(0.0);
    }
    let cluster = cluster_for_fragment(input);
    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    let n = surface.n;
    let v = surface.v;
    var illumination = float3(0.0);
    for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        if (local_light_already_baked(light,input)) { continue; }
        if ((!direct_light_source_enabled(light))) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if ((distance_to_light >= radius || distance_to_light <= 0.0001)) {
            continue;
        }
        if ((quad_light(light))) {
            
            
            let form_factor = quad_light_form_factor(light, input.world_position, n);
            if ((form_factor > 0.0)) {
                illumination += albedo * light.color_intensity.rgb
                    * quad_light_radiance(light, distance_to_light) * form_factor
                    * local_light_shadow_rgb(light, input.world_position, n);
            }
            continue;
        }
        let l = delta / distance_to_light;
        let h = normalize(v + l);
        let ndotl = max(dot(n, l), 0.0);
        let emission_visibility = emitter_visibility(light, l);
        if ((emission_visibility <= 0.0)) {
            continue;
        }
        if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if ((!q3map_fast_contribution_visible(light_scalar))) {
                continue;
            }
            let shadow_visibility = local_light_shadow_rgb(light, input.world_position, n);
            
            
            let radiance = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            illumination += albedo * radiance;
            continue;
        }
        if ((ndotl <= 0.0)) {
            continue;
        }
        let shadow_visibility = local_light_shadow_rgb(light, input.world_position, n);
        let attenuation = local_light_attenuation(light, distance_to_light);
        let radiance = light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emission_visibility
            * shadow_visibility
            * local_light_surface_scale(light);
        illumination += evaluate_clustered_pbr_value(surface, h, l, albedo,
            radiance, ndotl, local_light_already_baked(light,input));
    }
    return illumination;
}


float3 evaluate_clustered_pbr_value(PbrSurface surface, float3 h, float3 l, float3 albedo, float3 radiance, float ndotl, bool already_baked) {
let specular_n = surface.specular_n;
    let v = surface.v;
    let ndf = distribution_ggx(specular_n, h, surface.roughness);
    let g = geometry_smith(specular_n, v, l, surface.roughness);
    let f = fresnel_schlick(max(dot(h, v), 0.0), surface.f0);
    let spec_ndotl = max(dot(specular_n, l), 0.0);
    let denominator = max(4.0 * max(dot(specular_n, v), 0.0) * max(spec_ndotl, 1e-4), 1e-4);
    let specular = (ndf * g / denominator) * f;
    let kd = (float3(1.0) - f) * (1.0 - surface.metallic);
    let diffuse = kd * albedo / 3.14159265359;
    return djk_select(diffuse * radiance * ndotl,float3(0.0),already_baked) + specular * radiance * spec_ndotl;
}


float legacy_srgb_channel_to_linear(float value) {
let c = clamp(value, 0.0, 1.0);
    return djk_select(c / 12.92, pow((c + 0.055) / 1.055, 2.4), c > 0.04045);
}


float3 legacy_authored_fog_color(float3 color) {
return float3(
        legacy_srgb_channel_to_linear(color.r),
        legacy_srgb_channel_to_linear(color.g),
        legacy_srgb_channel_to_linear(color.b)
    );
}


float openjk_fog_texel_alpha(float texel_x) {
let x = clamp(texel_x, 0.0, 255.0);
    let table_index = floor(clamp(x / 32.0, 0.0, 1.0) * 255.0);
    let table_value = sqrt(table_index / 255.0);
    return floor(table_value * 255.0) / 255.0;
}


float openjk_global_fog_alpha(float forward_normalized) {
let texel = max(forward_normalized, 0.0) * 32.0;
    let x0 = floor(texel);
    let frac_x = frac(texel);
    let a0 = openjk_fog_texel_alpha(x0);
    let a1 = openjk_fog_texel_alpha(x0 + 1.0);
    return lerp(a0, a1, frac_x);
}


float4 apply_jump_shade(float4 color, float3 world_position) {
if ((!ENABLE_JUMP_SHADE || camera.jump_shade.w <= 0.0
        || (material_flags() & MATERIAL_FLAG_OPAQUE_STAGE) == 0u)) {
        return color;
    }
    
    
    
    let facet = cross(ddx(world_position), ddy(world_position));
    if ((abs(facet.y) <= 0.71 * length(facet))) {
        return color;
    }
    let line = camera.jump_shade.x;
    float3 tint = (float3)0;
    var strength = camera.jump_shade.w;
    if ((world_position.y < line)) {
        
        
        
        let depth = line - world_position.y;
        let range = camera.jump_shade.z;
        if ((depth <= range)) {
            let t = depth / range;
            tint = float3(min(t * 2.0, 1.0), min((1.0 - t) * 2.0, 1.0), 0.0);
        } else if (((int(floor((depth - range) / 16.0)) & 1) == 0)) {
            tint = float3(1.0, 0.0, 0.0);
        } else {
            tint = float3(1.0, 0.45, 0.75);
        }
    } else {
        
        
        let above_start = line + 1.0;
        let apex = camera.jump_shade.y;
        if ((world_position.y <= above_start || world_position.y > apex)) {
            return color;
        }
        let u = clamp((world_position.y - above_start) / max(apex - above_start, 1.0), 0.0, 1.0);
        tint = lerp(float3(0.0, 0.0, 0.35), float3(0.0, 0.7, 0.9), u);
        strength = strength * 0.85;
    }
    return float4(lerp(color.rgb, tint, strength), color.a);
}


float2 local_fog_ray_box(float3 origin, float3 direction, float3 mins, float3 maxs) {
var entry = 0.0;
    var exit = 1.0e30;
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        let d = direction[axis];
        if ((abs(d) < 1.0e-6)) {
            if ((origin[axis] < mins[axis] || origin[axis] > maxs[axis])) {
                return float2(1.0, 0.0);
            }
        } else {
            let t0 = (mins[axis] - origin[axis]) / d;
            let t1 = (maxs[axis] - origin[axis]) / d;
            entry = max(entry, min(t0, t1));
            exit = min(exit, max(t0, t1));
        }
    }
    return float2(entry, exit);
}


float local_brush_fog_distance(float3 world_position) {
let delta = world_position - camera.camera_pos_time.xyz;
    let distance_to_surface = length(delta);
    if ((legacy_fog.local_fog_count.x == 0u || distance_to_surface < 0.00001)) {
        return distance_to_surface;
    }
    let dir = delta / distance_to_surface;
    let requested_color = legacy_authored_fog_color(surface_fog.color_depth.rgb);
    var matched = false;
    var fogged_length = 0.0;
    for (var index = 0u; index < min(legacy_fog.local_fog_count.x, 16u); index = index + 1u) {
        let fog = legacy_fog.local_fogs[index];
        if ((abs(fog.color_depth.w - surface_fog.color_depth.w) > 0.01
            || any(abs(fog.color_depth.rgb - requested_color) > float3(0.001)))) {
            continue;
        }
        matched = true;
        let interval = local_fog_ray_box(camera.camera_pos_time.xyz, dir, fog.mins.xyz, fog.maxs.xyz);
        fogged_length = max(fogged_length,
            max(min(interval.y, distance_to_surface) - max(interval.x, 0.0), 0.0));
    }
    return djk_select(distance_to_surface, fogged_length, matched);
}


float4 apply_legacy_fog(float4 color, float3 world_position) {
let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if ((legacy_fog.values.x < 0.5)) {
        return color;
    }
    
    
    
    
    if ((surface_fog.flags.z > 1.5 || surface_fog.flags.y < -0.5)) {
        
        
        
        
        if ((surface_fog.flags.x > 0.5 && surface_fog.flags.y >= -0.5)) {
            return color;
        }
        if (((map_has_authored_fog && !has_map_fog)
            || (!map_has_authored_fog && !has_override))) {
            return color;
        }
        let fog = legacy_fog_color_amount(world_position);
        return float4(color.rgb * (1.0 - fog.a), color.a);
    }
    
    
    if ((drawfog_mode < 1.5)) {
        return color;
    }
    
    
    
    
    
    if ((drawfog_mode >= 1.5
        && map_has_authored_fog
        && has_map_fog)) {
        return color;
    }
    
    
    if ((map_has_authored_fog && !has_map_fog)) {
        return color;
    }
    if ((!map_has_authored_fog && !has_override)) {
        return color;
    }
    
    
    
    var fog_color = djk_select(
        float3(0.55, 0.62, 0.70),
        legacy_authored_fog_color(surface_fog.color_depth.rgb),
        has_map_fog
    );
    
    
    
    if ((surface_fog.flags.y > 1.5)) {
        fog_color = float3(1.0);
    } else if ((surface_fog.flags.y > 0.5)) {
        fog_color = float3(0.0);
    }
    let authored_depth = djk_select(1024.0, surface_fog.color_depth.a, has_map_fog);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    var local_normalized = radial_normalized;
    if ((has_map_fog && surface_fog.flags.x < 0.5)) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }
    let camera_forward = normalize(camera.camera_forward.xyz);
    let forward_distance = max(
        dot(world_position - camera.camera_pos_time.xyz, camera_forward),
        0.0
    );
    let forward_normalized = forward_distance / max(authored_depth, 0.001);
    let authored_scale = djk_select(1.0, legacy_fog.values.y, has_override);
    
    
    let global_map_amount = 1.0 - exp(
        -5.5412635 * authored_scale * forward_normalized * forward_normalized
    );
    let local_map_amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
    let map_amount = djk_select(
        local_map_amount,
        clamp(global_map_amount, 0.0, 1.0),
        surface_fog.flags.x > 0.5
    );
    
    
    let manual_amount = 1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26);
    let amount = djk_select(
        clamp(manual_amount, 0.0, 1.0),
        map_amount,
        has_map_fog
    );
    return float4(lerp(color.rgb, fog_color, amount), color.a);
}


float4 legacy_fog_dither_alpha(float4 fog, float2 pixel_position) {
if ((fog.a <= 0.0 || fog.a >= 1.0)) {
        return fog;
    }
    float bayer4[16] = {
         0.0,  8.0,  2.0, 10.0,
        12.0,  4.0, 14.0,  6.0,
         3.0, 11.0,  1.0,  9.0,
        15.0,  7.0, 13.0,  5.0
    };
    let x = uint(pixel_position.x) & 3u;
    let y = uint(pixel_position.y) & 3u;
    let ordered = (bayer4[y * 4u + x] + 0.5) / 16.0 - 0.5;
    let fog_luma = clamp(dot(fog.rgb, float3(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    let assumed_scene_luma = 0.15;
    let result_luma = lerp(assumed_scene_luma, fog_luma, fog.a);
    let dark_lsb = 1.0 / (255.0 * 12.92);
    let bright_lsb = 2.275 / 255.0;
    let linear_lsb = lerp(dark_lsb, bright_lsb, sqrt(result_luma));
    let color_span = max(abs(fog_luma - assumed_scene_luma), 0.12);
    let alpha_jitter = ordered * linear_lsb / color_span;
    return float4(fog.rgb, clamp(fog.a + alpha_jitter, 0.0, 1.0));
}


float4 legacy_separate_fog(float3 world_position) {
let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if ((legacy_fog.values.x < 0.5 || drawfog_mode < 0.5)) {
        return float4(0.0);
    }
    
    if ((surface_fog.flags.z > 1.5)) {
        return float4(0.0);
    }
    if ((map_has_authored_fog && !has_map_fog)) {
        return float4(0.0);
    }
    if ((!map_has_authored_fog && !has_override)) {
        return float4(0.0);
    }
    
    
    
    let geometry = surface_fog.flags.x < 0.5 || surface_fog.flags.w < 0.5;
    let legacy1_geometry = drawfog_mode < 1.5 && geometry;
    let legacy2_geometry = drawfog_mode >= 1.5
        && map_has_authored_fog
        && has_map_fog
        && geometry;
    let separate_pass = legacy1_geometry || legacy2_geometry;
    if ((!separate_pass)) {
        return float4(0.0);
    }
    return legacy_fog_color_amount(world_position);
}


float4 legacy_fog_color_amount(float3 world_position) {
let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let drawfog_mode = legacy_fog.values.w;
    let fog_color = djk_select(
        float3(0.55, 0.62, 0.70),
        legacy_authored_fog_color(surface_fog.color_depth.rgb),
        has_map_fog
    );
    let authored_depth = djk_select(1024.0, surface_fog.color_depth.a, has_map_fog);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    var local_normalized = radial_normalized;
    if ((has_map_fog && surface_fog.flags.x < 0.5)) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }
    let camera_forward = normalize(camera.camera_forward.xyz);
    let forward_distance = max(
        dot(world_position - camera.camera_pos_time.xyz, camera_forward),
        0.0
    );
    let forward_normalized = forward_distance / max(authored_depth, 0.001);
    let authored_scale = djk_select(1.0, legacy_fog.values.y, has_override);

    var amount = 0.0;
    if ((has_map_fog)) {
        if ((surface_fog.flags.x > 0.5)) {
            if ((drawfog_mode >= 1.5)) {
                
                
                
                let scaled = forward_normalized * authored_scale;
                amount = clamp(1.0 - exp(-5.5412635 * scaled * scaled), 0.0, 1.0);
            } else {
                
                
                amount = openjk_global_fog_alpha(forward_normalized * authored_scale);
            }
        } else {
            
            
            amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
        }
    } else {
        amount = clamp(
            1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26),
            0.0,
            1.0
        );
    }
    return float4(fog_color, amount);
}


float4 apply_ocean_legacy_fog(float4 color, float3 world_position) {
let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if ((legacy_fog.values.x < 0.5 || drawfog_mode < 0.5)) {
        return color;
    }
    if ((map_has_authored_fog && !has_map_fog)) {
        return color;
    }
    if ((!map_has_authored_fog && !has_override)) {
        return color;
    }
    
    
    let fog = legacy_fog_color_amount(world_position);
    return float4(lerp(color.rgb, fog.rgb, fog.a), color.a);
}


bool material_matches_planar_plane(float4 selected_plane) {
let material_len2 = dot(material.planar_plane.xyz, material.planar_plane.xyz);
    if ((material_len2 <= 0.5)) {
        return false;
    }
    let material_n = normalize(material.planar_plane.xyz);
    let selected_n = normalize(selected_plane.xyz);
    let alignment = dot(material_n, selected_n);
    let plane_delta = djk_select(
        abs(material.planar_plane.w + selected_plane.w),
        abs(material.planar_plane.w - selected_plane.w),
        alignment >= 0.0
    );
    return abs(alignment) > 0.999 && plane_delta < 2.0;
}


int planar_slot_for_surface(VertexOut input, bool promoted_environment) {
if ((!ENABLE_PLANAR_REFLECTIONS || planar_reflection.viewport.z <= 0.5)) {
        return -1;
    }
    let active_count = min(uint(planar_reflection.viewport.z + 0.5), 4u);
    for (var slot = 0u; slot < 4u; slot = slot + 1u) {
        if ((slot >= active_count)) {
            break;
        }
        let selected_plane = planar_reflection.planes[slot];
        let selected_n_len2 = dot(selected_plane.xyz, selected_plane.xyz);
        if ((selected_n_len2 <= 0.5)) {
            continue;
        }
        if ((promoted_environment)) {
            
            
            
            let selected_n = normalize(selected_plane.xyz);
            let distance_to_plane = abs(dot(selected_n, input.world_position) + selected_plane.w);
            if ((distance_to_plane < 0.5)) {
                return int(slot);
            }
        } else if ((material_matches_planar_plane(selected_plane))) {
            return int(slot);
        }
    }
    return -1;
}


float4 load_planar_texel(int2 pixel, int2 maximum, int slot) {
return textureLoad(
        planar_reflection_texture,
        clamp(pixel, int2(0), maximum),
        slot,
        0
    );
}


float4 sample_planar_reflection(float2 fragment_position, int slot, bool soften_environment) {
let dimensions_u = textureDimensions(planar_reflection_texture);
    let dimensions = float2(float(dimensions_u.x), float(dimensions_u.y));
    let main_viewport = max(planar_reflection.viewport.xy, float2(1.0));
    let pixel = int2(floor(fragment_position * dimensions / main_viewport));
    let maximum = int2(
        max(int(dimensions_u.x) - 1, 0),
        max(int(dimensions_u.y) - 1, 0)
    );
    let center = load_planar_texel(pixel, maximum, slot);
    if ((!soften_environment)) {
        return center;
    }

    
    
    
    
    
    
    let uv = clamp(
        fragment_position / main_viewport,
        float2(0.0),
        float2(1.0)
    );
    let texel = 1.0 / max(dimensions, float2(1.0));
    let radius = texel * 3.0;
    let softened =
        textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv, slot, 0.0) * 0.36
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv + float2(radius.x, 0.0), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv - float2(radius.x, 0.0), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv + float2(0.0, radius.y), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv - float2(0.0, radius.y), slot, 0.0) * 0.16;
    return float4(softened.rgb * 0.90, softened.a);
}


float4 ocean_cubic_weights(float a) {
let a2 = a*a;
    let a3 = a2*a;
    return float4(
        -a3 + a2*3.0 - a*3.0 + 1.0,
        a3*3.0 - a2*6.0 + 4.0,
        -a3*3.0 + a2*3.0 + a*3.0 + 1.0,
        a3
    ) / 6.0;
}


float4 ocean_texture_bicubic(float3 coords) {
let dims_u = textureDimensions(ocean_normal, 0);
    let dims = float2(float(dims_u.x), float(dims_u.y));
    let dims_inv = float2(1.0) / dims;
    let uv_texel = coords.xy * dims + float2(0.5);
    let fuv = frac(uv_texel);
    let wx = ocean_cubic_weights(fuv.x);
    let wy = ocean_cubic_weights(fuv.y);
    let g = float4(
        wx.x + wx.y,
        wx.z + wx.w,
        wy.x + wy.y,
        wy.z + wy.w
    );
    let base = floor(uv_texel);
    let h = float4(
        wx.y / max(g.x, 1e-8) - 1.5 + base.x,
        wx.w / max(g.y, 1e-8) + 0.5 + base.x,
        wy.y / max(g.z, 1e-8) - 1.5 + base.y,
        wy.w / max(g.w, 1e-8) + 0.5 + base.y
    ) * float4(dims_inv.x, dims_inv.x, dims_inv.y, dims_inv.y);
    let w = float2(
        g.x / max(g.x + g.y, 1e-8),
        g.z / max(g.z + g.w, 1e-8)
    );
    let layer = int(coords.z);
    let bottom = lerp(
        textureSampleLevel(ocean_normal, ocean_sampler, float2(h.y, h.w), layer, 0.0),
        textureSampleLevel(ocean_normal, ocean_sampler, float2(h.x, h.w), layer, 0.0),
        w.x
    );
    let top = lerp(
        textureSampleLevel(ocean_normal, ocean_sampler, float2(h.y, h.z), layer, 0.0),
        textureSampleLevel(ocean_normal, ocean_sampler, float2(h.x, h.z), layer, 0.0),
        w.x
    );
    return lerp(bottom, top, w.y);
}


float ocean_smith_masking_shadowing(float cos_theta, float alpha) {
let safe_sin = sqrt(max(1.0 - cos_theta*cos_theta, 1e-8));
    let a = cos_theta / max(alpha * safe_sin, 1e-8);
    let a_sq = a*a;
    return djk_select(0.0, (1.0 - 1.259*a + 0.396*a_sq) / max(3.535*a + 2.181*a_sq, 1e-8), a < 1.6);
}


float ocean_ggx_distribution(float cos_theta, float alpha) {
let a_sq = alpha*alpha;
    let d = 1.0 + (a_sq - 1.0) * cos_theta * cos_theta;
    return a_sq / max(3.14159265359 * d*d, 1e-8);
}


float3 ocean_environment(VertexOut input, float3 n, float3 view_dir, float ibl_roughness) {
if ((ENABLE_PLANAR_REFLECTIONS && planar_reflection.viewport.z > 0.5)) {
        let slot = planar_slot_for_surface(input, false);
        if ((slot >= 0)) {
            let tilt = n - float3(0.0, sign(n.y), 0.0);
            let perturb = (mul(float4(tilt, 0.0), camera.view_proj)).xy * float2(1.0,-1.0);
            let offset = clamp(perturb, float2(-1.0), float2(1.0)) * planar_reflection.viewport.xy * ocean_optics.params.y;
            return sample_planar_reflection(input.clip_position.xy + offset, slot, ibl_roughness > 0.25).rgb;
        }
    }
    if ((ENABLE_PBR && (lighting_settings.feature_flags.w & 256u) != 0u && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u)) {
        let reflection = reflect(-view_dir, n);
        let jka_reflection = normalize(float3(reflection.x, -reflection.z, reflection.y));
        let mip_count = max(textureNumLevels(reflection_probe_texture), 1u);
        let lod = clamp(ibl_roughness, 0.0, 1.0) * float(mip_count - 1u);
        return textureSampleLevel(
            reflection_probe_texture,
            reflection_probe_sampler,
            jka_reflection,
            lod
        ).rgb;
    }
    if (((lighting_settings.feature_flags.w & 255u) >= 1u && ocean.sky_ambient.w > 0.5)) {
        return sample_map_sky_renderer(reflect(-view_dir, n), ibl_roughness);
    }
    return float3(0.0);
}


float3 ocean_dynamic_lighting(VertexOut input, float3 n, float3 view_dir, float3 albedo, float roughness) {
if ((!(ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return float3(0.0);
    }
    let cluster = cluster_for_fragment(input);
    var illumination = float3(0.0);
    let f0 = float3(0.02);
    for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        if ((!direct_light_source_enabled(light))) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if ((distance_to_light >= radius || distance_to_light <= 0.0001)) {
            continue;
        }
        let l = delta / distance_to_light;
        let ndotl = max(dot(n, l), 0.0);
        let h = normalize(view_dir + l);
        if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if ((!q3map_fast_contribution_visible(light_scalar))) {
                continue;
            }
            illumination += albedo
                * light.color_intensity.rgb
                * light_scalar
                * emitter_visibility(light, l)
                * local_light_shadow_rgb(light, input.world_position, n);
            continue;
        }
        if ((ndotl <= 0.0)) {
            continue;
        }
        let attenuation = local_light_attenuation(light, distance_to_light);
        let radiance = light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emitter_visibility(light, l)
            * local_light_shadow_rgb(light, input.world_position, n)
            * local_light_surface_scale(light);
        let ndf = distribution_ggx(n, h, roughness);
        let g = geometry_smith(n, view_dir, l, roughness);
        let f = fresnel_schlick(max(dot(h, view_dir), 0.0), f0);
        let ndotv = max(dot(n, view_dir), 1e-4);
        let specular = (ndf * g / max(4.0 * ndotv * ndotl, 1e-4)) * f;
        let diffuse = (float3(1.0) - f) * albedo / 3.14159265359;
        illumination += (diffuse + specular) * radiance * ndotl;
    }
    return illumination;
}


float3 ocean_indirect_lighting(VertexOut input, float3 n, float3 albedo) {
var indirect = albedo * ocean.sky_ambient.rgb * 0.68;

    
    
    
    if ((ENABLE_IRRADIANCE_VOLUME && irradiance_volume_info.volume_enabled_pad.x > 0.5)) {
        let probe = bevy_irradiance_volume_light(input.world_position, n);
        if ((probe.weight > 0.0)) {
            indirect = probe.irradiance * albedo;
        }
    }

    return indirect;
}


float3 ocean_authored_blend_factor(uint id, float4 src, float4 dst) {
switch (id) {
        case 0u: { return float3(0.0); }
        case 1u: { return float3(1.0); }
        case 2u: { return src.rgb; }
        case 3u: { return float3(1.0)-src.rgb; }
        case 4u: { return float3(src.a); }
        case 5u: { return float3(1.0-src.a); }
        case 6u: { return dst.rgb; }
        case 7u: { return float3(1.0)-dst.rgb; }
        case 8u: { return float3(dst.a); }
        case 9u: { return float3(1.0-dst.a); }
        default: { return float3(min(src.a,1.0-dst.a)); }
    }
}


float3 ocean_authored_blend(float4 src, float4 dst, uint2 factors) {
return src.rgb * ocean_authored_blend_factor(factors.x,src,dst)
        + dst.rgb * ocean_authored_blend_factor(factors.y,src,dst);
}


float ocean_windrow_lod(uint index, uint live_offset, float middle, float far) {
if ((far >= 1.0)) {return ocean_windrow_far[index];}
    if ((middle >= 1.0 && far <= 0.0)) {return ocean_windrow_medium[index];}
    if ((middle <= 0.0)) {return ocean_windrow[live_offset+index];}
    if ((far > 0.0)) {return lerp(ocean_windrow_medium[index],ocean_windrow_far[index],far);}
    return lerp(ocean_windrow[live_offset+index],ocean_windrow_medium[index],middle);
}


float4 ocean_underwater_mirror(float3 world, float3 n, float3 view_dir) {
if ((ocean.hybrid_eye.z < 0.5)) { return float4(0.0); }
    let direction = reflect(-view_dir, n);
    
    if ((direction.y > -1e-3)) { return float4(0.0); }
    let eye = camera.camera_pos_time.xyz;
    let forward = camera.camera_forward.xyz;
    let dims = float2(textureDimensions(ocean_scene));
    let units = max(ocean.ocean_info.z, 1.0);
    let limit = 100.0 * units;
    var previous = 0.5;
    for (var i = 1u; i <= 24u; i += 1u) {
        let fraction = float(i) / 24.0;
        let along = max(fraction * fraction * limit, 1.0);
        let djk_point = world + direction * along;
        let clip = mul(float4(djk_point, 1.0), camera.view_proj);
        if ((clip.w <= 1e-4)) { break; }
        let uv = float2(clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
        if ((any(uv < float2(0.002)) || any(uv > float2(0.998)))) { break; }
        let scene = textureLoad(ocean_scene_depth, int2(uv * dims), 0).r;
        if ((scene < 999999.0 && dot(djk_point - eye, forward) >= scene)) {
            var low = previous;
            var high = along;
            for (var s = 0u; s < 5u; s += 1u) {
                let middle = (low + high) * 0.5;
                let probe = world + direction * middle;
                let c = mul(float4(probe, 1.0), camera.view_proj);
                let u = float2(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5);
                let d = textureLoad(ocean_scene_depth, int2(clamp(u, float2(0.0), float2(0.999)) * dims), 0).r;
                if ((d < 999999.0 && dot(probe - eye, forward) >= d)) { high = middle; } else { low = middle; }
            }
            let hit = world + direction * high;
            let c = mul(float4(hit, 1.0), camera.view_proj);
            let hit_uv = clamp(float2(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5), float2(0.0), float2(0.999));
            let receiver = textureLoad(ocean_scene_depth, int2(hit_uv * dims), 0).r;
            
            if ((receiver >= 999999.0 || abs(dot(hit - eye, forward) - receiver) > max(0.15 * units, receiver * 0.005))) {
                return float4(0.0);
            }
            let edge = min(min(hit_uv.x, hit_uv.y), min(1.0 - hit_uv.x, 1.0 - hit_uv.y));
            return float4(textureSampleLevel(ocean_scene, ocean_scene_sampler, hit_uv, 0.0).rgb, smoothstep(0.02, 0.08, edge));
        }
        previous = along;
    }
    return float4(0.0);
}


float4 ocean_surface_sample(VertexOut input, bool below) {
let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let world_m = input.ocean_uv_m;
    
    let dist = distance(input.world_position, camera.camera_pos_time.xyz) / units_per_meter;
    let map_size = ocean.ocean_info.y;

    
    
    
    
    
    let metres_per_pixel = max(length(ddx(world_m)), length(ddy(world_m)));

    
    
    
    
    
    let visual_mode = ocean.appearance_c.x;
    let tuned_foam_detail = max(ocean.appearance_a.x, djk_select(0.0, 1.0, visual_mode > 0.5));
    
    
    let tuned_foam_activity = ocean.appearance_a.y;
    let tuned_foam_gain = max(ocean.appearance_a.z,
        djk_select(0.0, djk_select(1.35, 1.15, visual_mode < 1.5), visual_mode > 0.5));

    
    
    
    var gradient_foam = float3(0.0);
    for (var i = 0u; i < 3u; i = i + 1u) {
        let scale = ocean.map_scales[i];
        let coords = float3(world_m * float2(1.0,-1.0) * scale.xy, float(i));
        let texels_per_metre = map_size * max(scale.x, scale.y);
        let texels_per_pixel = metres_per_pixel * texels_per_metre;
        let cascade_weight = 1.0 - smoothstep(0.75, 2.25, texels_per_pixel);
        let detail_mode = tuned_foam_detail;
        if (((cascade_weight > 0.001 || detail_mode > 0.5)
            && (abs(scale.w) > 0.0 || ocean.foam_color.a > 0.5))) {
            let bilinear_weight = min(1.0, map_size * min(scale.x, scale.y) * 0.1);
            var djk_sample = float4(0.0);
            if ((bilinear_weight >= 0.94 || (texels_per_pixel >= 0.70 && detail_mode < 1.5))) {
                djk_sample = textureSampleLevel(ocean_normal, ocean_sampler, coords.xy, int(i), 0.0);
            } else {
                let bicubic = ocean_texture_bicubic(coords);
                if ((bilinear_weight <= 0.01)) {
                    djk_sample = bicubic;
                } else {
                    let bilinear = textureSampleLevel(ocean_normal, ocean_sampler, coords.xy, int(i), 0.0);
                    djk_sample = lerp(bicubic, bilinear, bilinear_weight);
                }
            }
            
            
            let normal_weight = djk_select(cascade_weight, 1.0, detail_mode > 1.5);
            let foam_weight = djk_select(cascade_weight, 1.0, detail_mode > 0.5);
            gradient_foam += float3(djk_sample.x * scale.w * normal_weight,
                -djk_sample.y * scale.w * normal_weight, djk_sample.w * foam_weight);
        }
    }

    let phase = dot(world_m, ocean.swell.xy) * ocean.swell.z - ocean.swell_motion.x * ocean.swell_motion.w;
    gradient_foam = float3(gradient_foam.xy + ocean.swell.xy * ocean.swell.w * ocean.swell.z * cos(phase), gradient_foam.z);
    let wave_activity = djk_select(1.0, ocean.spray_planes[0].y, ocean.authored_plane.w > 0.5);
    
    
    let foam_gain = djk_select(1.0, ocean.spray_planes[0].w, ocean.authored_plane.w > 0.5);
    let raw_foam = gradient_foam.z;
    let activity_mode = tuned_foam_activity;
    let activity_gate = djk_select(wave_activity, 1.0, activity_mode >= 1.5);
    let heuristic_gate = djk_select(foam_gain, 1.0, activity_mode == 1.0 || activity_mode >= 2.5);
    gradient_foam = float3(gradient_foam.xy, raw_foam * activity_gate * heuristic_gate);
    
    let breaker_foam = smoothstep(0.0, 1.0, gradient_foam.z * 0.75 * tuned_foam_gain);
    var windrow_foam = 0.0;
    if ((ocean.surface.w > 0.5 && dist < 180.0 && metres_per_pixel < 0.75)) {
        let windrow_uv = frac(world_m / max(ocean.ocean_info.w, 1.0));
        let windrow_layer = uint(clamp(ocean.clipmap.w, 0.0, 1.0) + 0.5);
        let windrow_size = 256u;
        let windrow_cells = windrow_size * windrow_size;
        let p = windrow_uv * float(windrow_size) - float2(0.5);
        let base = int2(floor(p));
        let f = frac(p);
        let n = int(windrow_size);
        let x0 = uint((base.x % n + n) % n);
        let y0 = uint((base.y % n + n) % n);
        let x1 = (x0 + 1u) % windrow_size;
        let y1 = (y0 + 1u) % windrow_size;
        let offset = windrow_layer * windrow_cells;
        var mid_lod = 0.0;
        var far_lod = 0.0;
        if ((ocean.appearance_c.y > 0.5)) {
            let half_cells=djk_select(128.0,max(ocean.authored_plane.y,1.0),ocean.authored_plane.w > 0.5);
            let spacing=ocean.appearance_c.z;
            let world_pos=world_m*units_per_meter;
            let radius=max(abs(world_pos.x-ocean.clipmap.x),abs(world_pos.y-ocean.clipmap.y));
            let near_seam=half_cells*spacing*2.0;
            let middle_seam=half_cells*spacing*4.0;
            mid_lod=smoothstep(near_seam,near_seam+spacing*16.0,radius);
            far_lod=smoothstep(middle_seam,middle_seam+spacing*32.0,radius);
        }
        let a = ocean_windrow_lod(y0*windrow_size + x0,offset,mid_lod,far_lod);
        let b = ocean_windrow_lod(y0*windrow_size + x1,offset,mid_lod,far_lod);
        let c = ocean_windrow_lod(y1*windrow_size + x0,offset,mid_lod,far_lod);
        let d = ocean_windrow_lod(y1*windrow_size + x1,offset,mid_lod,far_lod);
        let transported = lerp(lerp(a,b,f.x), lerp(c,d,f.x), f.y);
        
        
        windrow_foam = smoothstep(0.08, 0.72, transported) * exp(-dist*0.0022);
    }
    windrow_foam *= activity_gate * heuristic_gate;
    
    
    let foam_factor = (1.0 - (1.0-breaker_foam) * (1.0-windrow_foam)) * ocean.foam_color.a;
    
    
    if ((ocean.appearance_b.w > 0.5)) {
        let debug_foam = djk_select(raw_foam,
            djk_select(gradient_foam.z, foam_factor, ocean.appearance_b.w >= 2.5),
            ocean.appearance_b.w >= 1.5);
        return float4(float3(clamp(debug_foam, 0.0, 1.0)), 1.0);
    }
    
    
    
    let normal_floor = djk_select(0.015, 0.4 * ocean.surface.y, tuned_foam_detail > 1.5);
    let normal_fade = lerp(normal_floor, ocean.surface.y, exp(-dist*0.0175));
    let interaction_plane = djk_select(ocean.authored_plane.y, ocean.spray_planes[0].x, ocean.authored_plane.w > 0.5);
    let interaction = sample_ocean_interaction(float3(world_m.x*units_per_meter, interaction_plane, world_m.y*units_per_meter));
    if ((interaction.w > 0.5)) {
        return float4(0.08+max(-interaction.x,0.0)*0.4,
            0.08+length(interaction.yz)*2.0, 0.08+max(interaction.x,0.0)*0.4, 1.0);
    }
    
    let interaction_lod = 1.0-smoothstep(0.75,2.0,metres_per_pixel/(4.0/units_per_meter));
    var n = normalize(float3(-gradient_foam.x*normal_fade-interaction.y*interaction_lod,
        1.0, -gradient_foam.y*normal_fade-interaction.z*interaction_lod));
    let coastal=sample_coastal(float3(world_m.x*units_per_meter,interaction_plane,world_m.y*units_per_meter));
    n=normalize(lerp(n,normalize(float3(-coastal.slope.x-interaction.y*interaction_lod,
        1.0,-coastal.slope.y-interaction.z*interaction_lod)),coastal.field.w));
    let view_dir = normalize(camera.camera_pos_time.xyz - input.world_position);
    n = djk_select(n, -n, below);
    let dot_nv = max(dot(n, view_dir), 2e-5);
    let authored_water = material.ocean_color.a >= 0.0;
    let roughness = clamp(djk_select(ocean.surface.x, material.ocean_material.w,
        authored_water && material.ocean_material.w >= 0.0 && ocean.authored_plane.z < 0.5), 0.001, 1.0);
    
    var fresnel = water_fresnel(dot_nv, roughness);
    if ((authored_water && material.ocean_material.x >= 0.0)) {
        let f0 = clamp(dot(material.ocean_material.rgb, float3(1.0/3.0)), 0.0, 1.0);
        fresnel = f0 + (1.0-f0)*pow(1.0-dot_nv, 5.0);
    }
    
    if ((below && 1.333 * 1.333 * (1.0 - dot_nv * dot_nv) > 1.0)) { fresnel = 1.0; }

    
    
    
    let ibl_roughness = clamp((1.0 - fresnel) * foam_factor + 0.4, 0.0, 1.0);

    
    
    
    let light_dir = normalize(-ocean.sun_direction_intensity.xyz);
    let sun_radiance = ocean.sun_color.rgb * ocean.sun_direction_intensity.w * ocean.appearance_b.z;
    let halfway = normalize(light_dir + view_dir);
    let dot_nl = max(dot(n, light_dir), 2e-5);
    let light_mask = ocean_smith_masking_shadowing(roughness, dot_nv);
    let view_mask = ocean_smith_masking_shadowing(roughness, dot_nl);
    let microfacet_distribution = ocean_ggx_distribution(max(dot(n, halfway), 0.0), roughness);
    let geometric_attenuation = 1.0 / (1.0 + light_mask + view_mask);
    var attenuation = float3(1.0);
    if ((ENABLE_CASCADED_SHADOWS && shadow_settings.light_direction_enabled.w > 0.5)) {
        attenuation = sun_shadow_transmission(input, n);
    }
    let specular = sun_radiance * (fresnel * microfacet_distribution * geometric_attenuation /
        (4.0 * dot_nv + 0.1) * attenuation);

    let sss_modifier = float3(0.9, 1.15, 0.85);
    let sss_height = max(0.0, input.ocean_wave_height + 2.5)
        * pow(max(dot(light_dir, -view_dir), 0.0), 4.0)
        * pow(0.5 - 0.5 * dot(light_dir, n), 3.0);
    let sss_near = 0.5*pow(dot_nv, 2.0);
    let lambertian = 0.5*dot_nl;
    let water_diffuse = (sss_height + sss_near) * sss_modifier / (1.0 + light_mask) + float3(lambertian);
    
    
    
    
    
    
    let foam_color = ocean.foam_color.rgb * ocean.appearance_b.y;
    let foam_diffuse = djk_select(foam_color, float3(1.0), visual_mode > 0.5);
    let direct_diffuse = lerp(water_diffuse, foam_diffuse, foam_factor)
        * (1.0 - fresnel) * attenuation * sun_radiance;

    
    
    let default_water_color = float3(0.010022826, 0.01960665, 0.02721178);
    var body_color = djk_select(ocean.water_color.rgb,
        material.ocean_color.rgb * ocean.water_color.rgb / default_water_color,
        authored_water && ocean.authored_plane.w < 0.5);
    if ((ocean.appearance_b.x == 1.0 || ocean.appearance_b.x >= 2.5)) {
        body_color = ocean.water_color.rgb;
    }
    
    
    
    var body_opacity = djk_select(0.0, material.ocean_color.a, authored_water);
    
    
    
    
    
    
    if ((authored_water && (material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u)) {
        body_color *= clamp(wave_value(material.wave_funcs.x, material.wave_rgb, shader_stage_time()), 0.0, 1.0);
    }
    if ((authored_water && (material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u)) {
        body_opacity *= clamp(wave_value(material.wave_funcs.y, material.wave_alpha, shader_stage_time()), 0.0, 1.0);
    }
    let albedo = lerp(body_color, foam_color, foam_factor);
    let environment = ocean_environment(input, n, view_dir, ibl_roughness);
    
    
    var below_environment = environment;
    if ((below)) {
        let mirror = ocean_underwater_mirror(input.world_position, n, view_dir);
        below_environment = lerp(environment, mirror.rgb, mirror.a);
    }
    let indirect = ocean_indirect_lighting(input, n, albedo);
    let local_lights = ocean_dynamic_lighting(input, n, view_dir, albedo, roughness);

    let dims = float2(textureDimensions(ocean_scene));
    let uv = input.clip_position.xy / dims;
    let water_depth = dot(input.world_position - camera.camera_pos_time.xyz, camera.camera_forward.xyz);
    let undistorted_depth = textureLoad(ocean_scene_depth, int2(input.clip_position.xy), 0).r;
    
    
    
    
    
    let sky_transmission_below = below && undistorted_depth >= 999999.0;
    let thickness = max(undistorted_depth - water_depth, 0.0);
    let edge = smoothstep(0.0, 0.06, min(min(uv.x, uv.y), min(1.0-uv.x, 1.0-uv.y)));
    let tilt = n - float3(0.0, djk_select(1.0, -1.0, below), 0.0);
    let screen_normal = (mul(float4(tilt, 0.0), camera.view_proj)).xy * float2(1.0,-1.0);
    let offset = clamp(screen_normal, float2(-1.0), float2(1.0)) * ocean_optics.params.y * edge * min(thickness / 64.0, 1.0);
    var refracted_uv = clamp(uv + offset, 0.5/dims, 1.0-0.5/dims);
    if ((dist < 180.0 && metres_per_pixel < 0.75)) {
        let sample_depth = textureLoad(ocean_scene_depth, int2(refracted_uv*dims), 0).r;
        if ((sample_depth <= water_depth + 1.0)) { refracted_uv = uv; }
    } else {
        
        
        refracted_uv = uv;
    }
    
    
    
    
    let transmission = textureSampleLevel(ocean_scene, ocean_scene_sampler, refracted_uv, 0.0).rgb;
    let surface_light = indirect + albedo * direct_diffuse + local_lights;
    
    
    
    
    let opaque_body_test = ocean.appearance_b.x >= 1.5;
    if ((opaque_body_test)) { body_opacity = max(body_opacity, 0.95); }
    
    
    
    if ((visual_mode > 0.5 && ocean.authored_plane.w > 0.5 && !below)) {
        body_opacity = max(body_opacity, djk_select(0.42, 0.72, visual_mode > 1.5));
    }
    
    
    if ((sky_transmission_below)) { body_opacity = 0.0; }
    var body_transmission = lerp(transmission, surface_light, clamp(body_opacity, 0.0, 1.0));
    
    
    let authored_blend = authored_water && material.ocean_waves.z > 0.0
        && !opaque_body_test && !sky_transmission_below;
    let factors = uint2(uint(max(material.ocean_waves.z-1.0,0.0)),uint(material.ocean_waves.w));
    var stage = float4(0.0);
    if ((authored_blend)) {
        
        
        let tint = body_color / max(material.ocean_color.rgb,float3(0.0001));
        stage = float4(material.ocean_blend_color.rgb*tint,body_opacity);
        body_transmission = ocean_authored_blend(stage,float4(transmission,1.0),factors);
    }
    
    let glossy = 1.0 - foam_factor;
    var color = body_transmission * (1.0-fresnel) * (1.0-foam_factor)
        + surface_light * foam_factor + (specular + environment * fresnel) * glossy;
    if ((below)) {
        
        let ratios = float3(38.0/7.5, 38.0/22.0, 1.0);
        let t = exp2(-4.321928 * ratios * length(input.world_position-camera.camera_pos_time.xyz) / max(ocean_optics.fog.w, 1.0));
        let depth = max(input.world_position.y-camera.camera_pos_time.y, 0.0);
        let ambient = ocean_optics.fog.rgb * exp2(-4.321928 * ratios * depth / max(ocean_optics.params.x, 1.0));
        var below_body = lerp(transmission, surface_light * t + ambient * (1.0-t), clamp(body_opacity, 0.0, 1.0));
        if ((authored_blend)) {
            below_body = ocean_authored_blend(float4(stage.rgb*t,stage.a),float4(transmission,1.0),factors);
        }
        color = below_body * (1.0-fresnel) * (1.0-foam_factor)
            + (surface_light * foam_factor + (specular + below_environment * fresnel) * glossy) * t
            + ambient * (1.0-t) * (fresnel + (1.0-fresnel)*foam_factor);
    }
    return float4(color, 1.0);
}


float baked_luminance(float3 rgb) {
return dot(rgb, float3(0.2126, 0.7152, 0.0722));
}


float old_sun_texel_visible(int2 pixel, float receiver_depth, float sky_receiver_depth, float depth_bias) {
let sky = textureLoad(sky_admission_texture, pixel, 4, 0);
    let caster = textureLoad(shadow_texture, pixel, 4, 0);
    let sky_ok = sky > 0.000001 && sky >= sky_receiver_depth - 0.0005;
    let caster_ok = receiver_depth + depth_bias >= caster;
    return djk_select(0.0, 1.0, sky_ok && caster_ok);
}


float original_sun_visibility(VertexOut input, float3 normal) {
let toward_old = normalize(lighting_settings.baked_sun_direction_strength.xyz);
    
    
    let receiver = input.world_position + toward_old * 1.5;
    let clip = mul(float4(receiver, 1.0), lighting_settings.original_sun_shadow_view_proj);
    if ((clip.w <= 0.0)) { return 0.0; }
    let ndc = clip.xyz / clip.w;
    if ((any(abs(ndc.xy) >= float2(0.995)) || ndc.z <= 0.0 || ndc.z >= 1.0)) { return 0.0; }
    let dims = int2(textureDimensions(shadow_texture));
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5);
    let texel_center = uv * float2(dims);
    let old_layer = 4;
    let encoded_receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let slope = 1.0 - max(dot(normalize(normal), toward_old), 0.0);
    let depth_bias = 0.00035 + 0.001 * slope;
    
    
    let radius = lighting_settings.baked_indirect_adjust.z;
    let center_pixel = clamp(int2(floor(texel_center)), int2(0), dims - int2(1));
    var sum = old_sun_texel_visible(center_pixel, ndc.z, encoded_receiver_depth, depth_bias);
    for (var k = 0; k < 4; k += 1) {
        let corner = float2(djk_select(-1.0, 1.0, (k & 1) != 0),
            djk_select(-1.0, 1.0, (k & 2) != 0));
        let loc = clamp(int2(floor(texel_center + corner * radius)),
            int2(0), dims - int2(1));
        sum += old_sun_texel_visible(loc, ndc.z, encoded_receiver_depth, depth_bias);
    }
    if ((sum <= 0.0 || sum >= 5.0 || radius <= 0.001)) {
        return sum * 0.2;
    }
    
    var visible = 0.0;
    for (var y = 0; y < 4; y += 1) {
        for (var x = 0; x < 4; x += 1) {
            let step_xy = (float2(float(x), float(y)) - float2(1.5)) / 1.5;
            let loc = clamp(int2(floor(texel_center + step_xy * radius)),
                int2(0), dims - int2(1));
            visible += old_sun_texel_visible(loc, ndc.z, encoded_receiver_depth, depth_bias);
        }
    }
    return visible * 0.0625;
}


float3 baked_sky_overlay_gain(float2 uv) {
let packed = textureSampleLevel(static_sun_aux, lightmap_sampler, uv, 0.0).gba;
    return packed / max(float3(1.0) - packed, float3(0.001));
}


float3 baked_indirect_tone(float3 rgb) {
let intensity = lighting_settings.baked_indirect_adjust.x;
    let saturation = lighting_settings.baked_indirect_adjust.y;
    let luminance = max(baked_luminance(rgb), 0.0);
    var curve_gain = 1.0;
    let power = lighting_settings.baked_indirect_curve.x;
    if ((power > 1.0001)) {
        
        
        
        let low_light_gain = pow(clamp(luminance, 0.0, 1.0), power - 1.0);
        let highlight_weight = smoothstep(0.35, 0.85, luminance) *
            lighting_settings.baked_indirect_curve.y;
        curve_gain = lerp(low_light_gain, 1.0, highlight_weight);
    }
    let gray = float3(luminance);
    return max(lerp(gray, rgb, saturation) * (intensity * curve_gain), float3(0.0));
}


float3 baked_file_to_linear(float3 rgb) {
return djk_select(rgb / 12.92, pow((rgb + float3(0.055)) / 1.055, float3(2.4)), rgb > float3(0.04045));
}


float3 baked_linear_to_file(float3 rgb) {
return djk_select(rgb * 12.92, 1.055 * pow(max(rgb, float3(0.0)), float3(1.0 / 2.4)) - 0.055, rgb > float3(0.0031308));
}


float3 subtract_authored_baked_sun(float3 lightmap, float flux, VertexOut input) {
let fit = input.baked_sun_fit;
    let strength = lighting_settings.baked_sun_direction_strength.w;
    var remaining = lightmap;
    if ((strength > 0.0 && flux > 0.0)) {
        var encoded = lightmap;
        if ((fit.w > 0.0)) { encoded = baked_linear_to_file(encoded); }
        let compensated = encoded * abs(fit.w);
        let maximum = max(max(compensated.r, compensated.g), compensated.b);
        
        
        var raw_gamma = compensated * 255.0;
        if ((fit.x > 0.0)) {
            let raw_maximum = -fit.x * log(max(1.0 - min(maximum, 254.5 / 255.0), 0.5 / 255.0));
            raw_gamma = compensated / max(maximum, 0.00001) * raw_maximum;
        }
        let raw = pow(max(raw_gamma / 255.0, float3(0.0)), float3(fit.y)) * 255.0;
        let direct = lighting_settings.baked_sun_radiance.rgb * (255.0 * flux * strength);
        let residual = max(raw - direct, float3(0.0));
        let gamma_residual = pow(residual / 255.0, float3(1.0 / fit.y)) * 255.0;
        let peak = max(max(gamma_residual.r, gamma_residual.g), gamma_residual.b);
        encoded = gamma_residual / max(peak, 255.0) / abs(fit.w);
        if ((fit.x > 0.0)) {
            encoded = gamma_residual / max(peak, 0.00001) * (1.0 - exp(-peak / fit.x)) / abs(fit.w);
        }
        if ((fit.w > 0.0)) { encoded = baked_file_to_linear(encoded); }
        remaining = min(lightmap, max(encoded, float3(0.0)));
    }
    let debug_mode = lighting_settings.baked_sun_debug_mode.x;
    if ((debug_mode == 1u)) {
        let fraction = clamp((baked_luminance(lightmap) - baked_luminance(remaining)) / max(baked_luminance(lightmap), 0.001), 0.0, 1.0);
        return float3(fraction, fraction * 0.16, 0.0);
    }
    if ((debug_mode == 2u)) {
        let facing = max(dot(normalize(input.world_normal), normalize(lighting_settings.baked_sun_direction_strength.xyz)), 0.001);
        let visibility = clamp(flux / facing, 0.0, 1.0);
        return lerp(float3(1.0, 0.03, 0.02), float3(0.02, 1.0, 0.03), visibility);
    }
    return remaining;
}


float3 sample_authored_baked_sun(float3 lightmap, VertexOut input) {
if ((lighting_settings.baked_sun_direction_strength.w <= 0.0 && lighting_settings.baked_sun_debug_mode.x == 0u)) {
        return baked_indirect_tone(lightmap);
    }
    let dimensions = int2(textureDimensions(lightmap_texture));
    let position = input.lightmap_uv * float2(dimensions) - float2(0.5);
    let origin = int2(floor(position));
    let fraction = frac(position);
    int2 offsets[4] = {int2(0, 0), int2(1, 0), int2(0, 1), int2(1, 1)};
    let weights = float4((1.0 - fraction.x) * (1.0 - fraction.y), fraction.x * (1.0 - fraction.y),
        (1.0 - fraction.x) * fraction.y, fraction.x * fraction.y);
    var result = float3(0.0);
    for (var i = 0u; i < 4u; i += 1u) {
        let coordinate = clamp(origin + offsets[i], int2(0), dimensions - int2(1));
        let texel = textureLoad(lightmap_texture, coordinate, 0);
        result += subtract_authored_baked_sun(texel.rgb, texel.a, input) * weights[i];
    }
    if ((lighting_settings.baked_sun_debug_mode.x == 0u)) { return baked_indirect_tone(result); }
    return result;
}


float3 remove_baked_sun(float3 lightmap, float flux, VertexOut input) {
if ((!ENABLE_BAKED_SUN_RELIGHT)) { return lightmap; }
    
    if ((lighting_settings.baked_sun_debug_mode.y != 0u && input.baked_sun_fit.z == 4.0 && input.shell_kind == 0u)) { return baked_indirect_tone(lightmap); }
    if ((input.baked_sun_fit.z == 4.0)) { return sample_authored_baked_sun(lightmap, input); }
    
    
    if (((lighting_settings.baked_sun_debug_mode.z & 16u) != 0u)) { return baked_indirect_tone(lightmap); }
    let strength = lighting_settings.baked_sun_direction_strength.w;
    var remaining = lightmap;
    let toward_old = normalize(lighting_settings.baked_sun_direction_strength.xyz);
    let old_facing = max(dot(normalize(input.world_normal), toward_old), 0.0);
    let fit_kind = uint(input.baked_sun_fit.z + 0.5);
    var visibility = djk_select(1.0, 0.0, fit_kind == 3u);
    let shadow_map_requested = lighting_settings.original_sun_shadow_params.x > 0.5;
    let shadow_map_ready = lighting_settings.original_sun_shadow_params.z > 0.5;
    if ((shadow_map_requested && fit_kind == 0u)) {
        
        
        visibility = 0.0;
        if ((shadow_map_ready)) {
            visibility = original_sun_visibility(input, input.world_normal);
        }
    }
    let sun_rgb = max(lighting_settings.baked_sun_radiance.rgb, float3(0.0)) * old_facing;
    let sun_y = baked_luminance(sun_rgb);
    let y = baked_luminance(lightmap);
    var removed_y = 0.0;
    if ((old_facing > 0.0 && sun_y > 0.00001 && visibility > 0.0 && strength > 0.0)) {
        
        
        
        
        
        
        let budget = y * lighting_settings.baked_indirect_adjust.w;
        let sun_unit = sun_rgb / sun_y;
        let channel_budget = min(
            min(lightmap.r / max(sun_unit.r, 0.001), lightmap.g / max(sun_unit.g, 0.001)),
            lightmap.b / max(sun_unit.b, 0.001));
        var energy = min(min(sun_y, budget), channel_budget);
        if ((fit_kind == 1u)) {
            
            
            
            energy = min(channel_budget, min(input.baked_sun_fit.y,
                max(y - input.baked_sun_fit.x, 0.0)));
        }
        removed_y = energy * strength * visibility;
        remaining = max(lightmap - sun_unit * removed_y, float3(0.0));
    }

    let debug_mode = lighting_settings.baked_sun_debug_mode.x;
    if ((debug_mode == 1u)) {
        
        
        let removed_fraction = clamp(removed_y / max(y, 0.001), 0.0, 1.0);
        return float3(removed_fraction, removed_fraction * 0.16, 0.0);
    }
    if ((debug_mode == 2u)) {
        if ((old_facing <= 0.0)) { return float3(0.02, 0.03, 0.12); }
        if ((!shadow_map_requested)) { return float3(1.0, 0.45, 0.02); }
        if ((shadow_map_requested && !shadow_map_ready)) { return float3(0.1, 0.2, 1.0); }
        var shown_visibility = visibility;
        if ((fit_kind == 1u)) {
            shown_visibility = clamp((y - input.baked_sun_fit.x) / max(input.baked_sun_fit.y, 0.001), 0.0, 1.0);
        }
        if ((shown_visibility <= 0.001)) { return float3(1.0, 0.03, 0.02); }
        return float3(0.02, shown_visibility, 0.03);
    }
    
    
    remaining = baked_indirect_tone(remaining);
    return remaining;
}


float3 light_bsp_surface(float3 coarse_lightmap, float flux, VertexOut input) {
let fully_realtime = (lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) != 0u;
    let static_receiver = !fully_realtime && static_sun_lightmap_receiver(input);
    float3 lightmap=coarse_lightmap;
    if (!fully_realtime && (lighting_settings.baked_sun_debug_mode.w & (1u<<15u))!=0u && baked_local_receiver(input)) {
        lightmap=max(lightmap+adaptive_local_delta(input.lightmap_uv),float3(0.0));
    }
    if (static_receiver
        && (lighting_settings.baked_sun_debug_mode.w & ((1u << 10u) | (1u << 11u) | 1u)) == 0u
        && (lighting_settings.baked_sun_debug_mode.z & 8u) == 0u
        && (flux <= 0.0 || !ENABLE_CASCADED_SHADOWS || shadow_settings.light_direction_enabled.w < 1.5)) {
        if (flux > 0.0 && lighting_settings.runtime_sun_radiance.w > 0.5) {
            return max(lightmap, float3(0.0));
        }
        return lightmap;
    }
    let cached_vertex = (lighting_settings.baked_sun_debug_mode.w & (1u << 12u)) != 0u && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE) && (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) == 0u && (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && input.shell_kind == 0u;
    float3 unshadowed = (float3)0;
    if (fully_realtime) {
        
        
        
        
        unshadowed = lighting_settings.map_ambient.rgb;
    } else if (cached_vertex) {
        unshadowed = lightmap;
    } else if (static_receiver) {
        unshadowed = shade_composed_sun(lightmap, flux, input);
    } else {
        unshadowed = lightmap;
        if (!composed_lightmap_receiver(input)) {
            unshadowed = remove_baked_sun(lightmap, flux, input);
        }
    }
    if (static_receiver && (lighting_settings.baked_sun_debug_mode.w & (1u<<11u))!=0u) return unshadowed;
    var remaining = unshadowed;
    if (!fully_realtime && !cached_vertex
        && (lighting_settings.baked_sun_debug_mode.w & 1u) != 0u) { remaining = shade_baked_local(unshadowed, input); }
    if ((static_receiver || (cached_vertex && (lighting_settings.baked_sun_debug_mode.w & (1u << 13u)) != 0u) || lighting_settings.baked_sun_debug_mode.x != 0u
        || lighting_settings.runtime_sun_radiance.w < 0.5)) {
        return remaining;
    }
    let facing = max(dot(normalize(input.world_normal), normalize(lighting_settings.runtime_sun_direction.xyz)), 0.0);
    if ((facing <= 0.0 || all(lighting_settings.runtime_sun_radiance.rgb <= float3(0.0)))) { return remaining; }
    float3 visibility = sun_shadow_transmission(input, input.world_normal);
    return remaining + lighting_settings.runtime_sun_radiance.rgb * facing * visibility;
}


float4 shade_surface(VertexOut vertex, bool front) {
var input = vertex;
    let classic_flags = djk_select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let classic_fullbright = (classic_flags & CLASSIC_FULLBRIGHT) != 0u;
    let classic_vertex_light = (classic_flags & CLASSIC_VERTEX_LIGHT) != 0u;
    let classic_lightmap_only = (classic_flags & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let ninja_snow = ENABLE_SURFACE_DEFORMATION && !classic_lightmap_only &&
        ninja_snow_receiver_active(input.shell_kind, material_flags_w(), material_tc_gen(), material_flags());
    var snow = djk_make_NinjaSnowShading(float3(1.0), input.world_normal, 1.0);
    if ((ninja_snow)) {
        snow = ninja_snow_material(input.world_position, input.world_normal, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
        input.world_normal = snow.normal;
    }
    let explicit_lightmap_stage = (material_flags() & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    let has_lightmap = (material_flags() & MATERIAL_FLAG_HAS_LIGHTMAP) != 0u;
    let opaque_stage = (material_flags() & MATERIAL_FLAG_OPAQUE_STAGE) != 0u;
    let vertex_baked_pbr = opaque_stage && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u;
    if ((ENABLE_PLANAR_REFLECTIONS && dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.5
        && dot(camera.clip_plane.xyz, input.world_position) + camera.clip_plane.w < 0.0)) {
        discard;
    }
    
    if ((input.ocean_vertex > 0.5)) {
        if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
            return float4(float3(0.035) + runtime_dynamic_light_debug(input), 1.0);
        }
        let units_per_meter = max(ocean.ocean_info.z, 0.001);
        let coastal=sample_coastal(float3(input.ocean_uv_m.x*units_per_meter,
            ocean.spray_planes[0].x,input.ocean_uv_m.y*units_per_meter));
        if ((coastal.field.w>0.999 && coastal.field.y<0.02)) {discard;}
        if ((!ocean_mask_contains(int(round(input.ocean_vertex)) - 2, input.ocean_uv_m * units_per_meter))) {
            discard;
        }
        
        
        
        let ocean_color = ocean_surface_sample(input, !front);
        
        if ((ENABLE_LEGACY_FOG && ocean.appearance_b.w < 0.5)) {
            return apply_ocean_legacy_fog(ocean_color, input.world_position);
        }
        return ocean_color;
    }
    
    let encoded_tint = uses_legacy_constant_tint(material.header.w);
    var stage_color = float4(djk_select(material.color.rgb, float3(1.0), encoded_tint), material.color.a);
    if (((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
        stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a);
    } else if (((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u)) {
        stage_color = float4(
            stage_color.rgb * (float3(1.0) - input.color.rgb),
            stage_color.a);
    }
    if (((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * input.color.a;
    } else if (((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * (1.0 - input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
    if (((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a); }
    if ((ENABLE_BAKED_SUN_RELIGHT && (material_flags_w() & MATERIAL_FLAG_SKY_OVERLAY) != 0u
        && (lighting_settings.baked_sun_debug_mode.w & (1u << 8u)) != 0u)) {
        
        stage_color = float4(stage_color.rgb * baked_sky_overlay_gain(input.lightmap_uv), stage_color.a);
    }

    let authored_planar = ENABLE_PLANAR_REFLECTIONS && (material_flags() & MATERIAL_FLAG_PLANAR_REFLECTION) != 0u;
    let tcgen_environment = material_tc_gen() == 3u;
    let environment_mode = ENABLE_PLANAR_REFLECTIONS && planar_reflection.viewport.w > 0.5;
    
    
    
    
    
    
    
    let authored_environment_effect = (material_flags_w() & MATERIAL_FLAG_AUTHORED_ENVIRONMENT) != 0u;
    let promoted_environment = tcgen_environment && environment_mode && !authored_environment_effect;
    let planar_candidate = authored_planar || promoted_environment;
    let planar_debug_surface = (material_flags() & MATERIAL_FLAG_PLANAR_DEBUG) != 0u || promoted_environment;
    var planar_debug_mode = 0u;
    if ((ENABLE_PLANAR_DEBUG)) {
        planar_debug_mode = uint(planar_reflection.debug.x + 0.5);
    }
    var planar_slot = -1;
    if ((ENABLE_PLANAR_REFLECTIONS)) {
        planar_slot = planar_slot_for_surface(input, promoted_environment);
    }
    let selected_plane = planar_slot >= 0;

    
    
    
    if ((planar_debug_mode == 1u && planar_debug_surface)) {
        let candidate_color = djk_select(
            float3(1.0, 0.45, 0.05),
            float3(0.05, 0.85, 1.0),
            authored_planar
        );
        return float4(candidate_color, 1.0);
    }

    
    
    
    if ((planar_debug_mode == 2u && planar_debug_surface)) {
        let selection_color = djk_select(
            float3(0.95, 0.05, 0.08),
            float3(0.05, 1.0, 0.18),
            selected_plane
        );
        return float4(selection_color, 1.0);
    }

    let has_pbr_brdf_map = ninja_snow || (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    let static_pbr_path = ENABLE_DELUXE
        && has_pbr_brdf_map
        && classic_flags == 0u
        && (((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0) || vertex_baked_pbr);
    let reflection_pbr_path = (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u;
    let gi_pbr_path = (ENABLE_VOXEL_GI || ENABLE_CACHED_WORLD_GI) && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u;
    
    
    
    let irradiance_pbr_path = ENABLE_IRRADIANCE_VOLUME
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u;
    let dynamic_pbr_path = has_pbr_brdf_map
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && (ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS);
    let needs_pbr_surface = ENABLE_PBR
        && (static_pbr_path || reflection_pbr_path || gi_pbr_path || irradiance_pbr_path || dynamic_pbr_path);

    let wake_slope = vanilla_wake_slope(input.world_position, material_flags_w(), material_flags(), material_tc_gen());
    input.world_normal = vanilla_wake_normal(input.world_normal, wake_slope);
    var shared_frame = float3x3(
        float3(1.0, 0.0, 0.0),
        float3(0.0, 1.0, 0.0),
        float3(0.0, 0.0, 1.0)
    );
    let needs_shared_frame = (ENABLE_POM && (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) != 0u)
        || (needs_pbr_surface && (material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u);
    if ((PBR_SHARED_TANGENT_FRAME && needs_shared_frame)) {
        shared_frame = cotangent_frame(input);
    }
    let surface_uv = vanilla_wake_uv(parallax_uv(input, shared_frame), wake_slope);
    var source_sample = textureSample(base_texture, base_sampler, surface_uv);
    if ((ENABLE_DETAIL_TEXTURES && (material_flags_w() & MATERIAL_FLAG_DETAIL) != 0u)) {
        
        
        
        
        
        
        var detail_weight = 1.0;
        if ((pbr_settings.deluxe.z > 0.5)) {
            let fade_distance = max(pbr_settings.deluxe.w, 1.0);
            let to_surface = input.world_position - camera.camera_pos_time.xyz;
            
            
            let distance_ratio_sq = dot(to_surface, to_surface) / (fade_distance * fade_distance);
            let far_weight = clamp(distance_ratio_sq * distance_ratio_sq, 0.0, 1.0);
            detail_weight = 1.0 - far_weight;
        }

        if ((detail_weight > 0.0)) {
            let detail_linear = textureSample(
                detail_texture,
                detail_sampler,
                surface_uv * 8.0
            ).rgb;
            
            
            let lo = detail_linear * 12.92;
            let hi = 1.055 * pow(max(detail_linear, float3(0.0)), float3(1.0 / 2.4)) - 0.055;
            let detail_encoded = djk_select(lo, hi, detail_linear > float3(0.0031308));
            let detail_factor = detail_encoded * 2.0;

            let faded_detail_factor = lerp(float3(1.0), detail_factor, detail_weight);
            source_sample = float4(source_sample.rgb * faded_detail_factor, source_sample.a);
        }
    }

    
    
    
    
    var authored_portal_sample = float4(0.0);
    var authored_portal_sampled = false;
    if ((planar_candidate && selected_plane)) {
        let debug_raw = planar_debug_mode == 4u || planar_debug_mode == 5u;
        let reflected = sample_planar_reflection(
            input.clip_position.xy,
            planar_slot,
            promoted_environment && !debug_raw
        );
        if ((debug_raw)) {
            return float4(reflected.rgb, 1.0);
        }
        if ((promoted_environment)) {
            
            
            
            
            
            
            
            
            let blended_environment = (material_flags() & MATERIAL_FLAG_BLENDED_ENVIRONMENT) != 0u;
            let response = djk_select(
                float3(1.0),
                source_sample.rgb,
                blended_environment
            );
            source_sample = float4(reflected.rgb * response, source_sample.a);
        } else if ((authored_planar && (material_flags_w() & (MATERIAL_FLAG_PLANAR_SRC_ALPHA | MATERIAL_FLAG_PLANAR_ONE_MINUS_SRC_ALPHA)) != 0u)) {
            
            
            
            authored_portal_sample = reflected;
            authored_portal_sampled = true;
        } else {
            source_sample = reflected;
        }
    } else if (((planar_debug_mode == 4u || planar_debug_mode == 5u) && planar_debug_surface)) {
        return float4(0.95, 0.05, 0.75, 1.0);
    }

    
    
    
    let explicit_lightmap_flux = source_sample.a;
    if ((explicit_lightmap_stage)) { source_sample.a = 1.0; }

    
    
    if ((explicit_lightmap_stage)) {
        if ((classic_fullbright || (classic_vertex_light && classic_lightmap_only))) {
            source_sample = float4(1.0);
        } else if ((classic_vertex_light)) {
            source_sample = float4(input.color.rgb, source_sample.a);
        }
    }

    
    
    
    
    if ((classic_lightmap_only && has_lightmap
        && !explicit_lightmap_stage
        && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u)) {
        if ((opaque_stage)) {
            source_sample = float4(1.0);
            stage_color = float4(1.0);
        } else {
            discard;
        }
    }

    
    
    
    
    
    
    
    let relight_explicit = ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && explicit_lightmap_stage && input.lightmap_uv.x >= 0.0;
    
    let relight_vertex_overlay = ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_VERTEX_OVERLAY) != 0u && !explicit_lightmap_stage;
    let relight_vertex_lit = (ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u
        && !explicit_lightmap_stage) || relight_vertex_overlay;
    if ((relight_explicit || relight_vertex_lit)) {
        let baked = light_bsp_surface(djk_select(input.color.rgb, source_sample.rgb, relight_explicit),
            djk_select(0.0, explicit_lightmap_flux, relight_explicit), input);
        if ((lighting_settings.baked_sun_debug_mode.x != 0u)) {
            return float4(baked, djk_select(stage_color.a, source_sample.a, relight_explicit));
        }
        if ((relight_explicit)) {
            source_sample = float4(baked, djk_select(source_sample.a, 1.0, input.baked_sun_fit.z == 4.0 || composed_lightmap_receiver(input)));
        } else {
            
            
            stage_color = float4(material.color.rgb * baked, stage_color.a);
        }
    }
    
    
    float4 base = (float4)0;
    if ((encoded_modulation_stage() && !relight_vertex_lit)) {
        base = legacy_encoded_modulate(source_sample, stage_color);
    } else {
        base = legacy_constant_sample(base_texel_linear(source_sample), material.color.rgb, encoded_tint) * stage_color;
    }
    if ((ninja_snow)) { base = ninja_snow_apply_albedo(base, snow); }
    
    
    
    
    let mask_alpha = djk_select(base.a, source_sample.a * material.color.a,
        (material_flags() & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if ((ENABLE_ALPHA_TEST && material_alpha_rejects(mask_alpha))) {
        discard;
    }
    if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        
        
        if ((!opaque_stage)) {
            discard;
        }
        var debug_light = float3(0.0);
        if (((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)) {
            debug_light = runtime_dynamic_light_debug(input);
        }
        return float4(float3(0.035) + debug_light, base.a);
    }
    let weather = weather_surface_response(input);
    let wetness = weather.wetness;
    let puddle = weather.puddle;
    
    
    var weather_debug_mode = 0u;
    if ((ENABLE_WEATHER_SURFACE)) {
        weather_debug_mode = uint(max(weather_surface.puddle.w, 0.0) + 0.5);
    }
    if ((ENABLE_WEATHER_SURFACE && weather_debug_mode != 0u)) {
        return float4(weather_surface_debug(input, weather, weather_debug_mode), 1.0);
    }
    if ((ENABLE_WEATHER_SURFACE && wetness > 0.001)) {
        base = float4(weather_wet_albedo(base.rgb, weather) * weather_ripple_relief(weather) * weather_water_depth_tint(weather), base.a);
    }
    
    
    let albedo_texel = base_texel_linear(source_sample).rgb;
    let raw_albedo = djk_select(albedo_texel, albedo_texel * snow.color_scale, ninja_snow && ninja_snow_composite_mode());
    let albedo = djk_select(base.rgb, raw_albedo * material.color.rgb, vertex_baked_pbr);
    let source_map_unbaked_receiver = ENABLE_SOURCE_MAP_WORLD
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u;
    if ((ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u)) {
        
        
        base = float4(albedo * lighting_settings.map_ambient.rgb, base.a);
    }
    var reflection_lighting = djk_select(stage_color.rgb, stage_color.rgb * material.color.rgb, encoded_tint);
    var shared_pbr = default_pbr_surface(input, albedo, weather);
    if ((PBR_SHARED_MATERIAL_EVAL && needs_pbr_surface)) {
        shared_pbr = evaluate_pbr_surface(input, albedo, surface_uv, weather, shared_frame);
    }
    if ((ninja_snow && ENABLE_PBR)) {
        shared_pbr.n = snow.normal;
        shared_pbr.specular_n = weather_reflection_normal(snow.normal, weather);
        shared_pbr.roughness = weather_wet_roughness(snow.roughness, weather);
    }

    
    
    
    
    
    if ((irradiance_pbr_path)) {
        var indirect_normal = normalize(input.world_normal);
        var diffuse_color = albedo;
        var diffuse_occlusion = 1.0;
        if ((ENABLE_PBR)) {
            let surface = pbr_surface_for_path(
                input,
                albedo,
                surface_uv,
                weather,
                shared_frame,
                shared_pbr
            );
            indirect_normal = surface.n;
            diffuse_color = diffuse_color * (1.0 - surface.metallic);
            diffuse_occlusion = surface.ao;
        }
        let probe = bevy_irradiance_volume_light(input.world_position, indirect_normal);
        
        
        
        base = float4(probe.irradiance * diffuse_color * diffuse_occlusion, base.a);
    }

    
    
    
    if (((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0)) {
        let lightmap_sample = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv);
        var lightmap_color = lightmap_sample.rgb;
        if ((classic_fullbright)) {
            
            
            lightmap_color = float3(1.0);
        } else if ((classic_vertex_light)) {
            
            
            lightmap_color = djk_select(input.color.rgb, float3(1.0), classic_lightmap_only);
        }
        if ((ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
            && (material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) == 0u)) {
            lightmap_color = light_bsp_surface(lightmap_color, lightmap_sample.a, input);
            if ((lighting_settings.baked_sun_debug_mode.x != 0u)) {
                return float4(lightmap_color, base.a);
            }
        }
        if ((classic_lightmap_only)) {
            
            
            base = float4(lightmap_color, base.a);
        } else {
            base = float4(implicit_lightmap_rgb(base.rgb, lightmap_color), base.a);
        }
        reflection_lighting = lightmap_color;
        if ((ENABLE_PBR && ENABLE_DELUXE && has_pbr_brdf_map && classic_flags == 0u)) {
            
            
            let pbr_lightmap = djk_select(lightmap_color, legacy_rgb_decode(lightmap_color), (pbr_settings.values.w & 2u) != 0u);
            let baked = static_baked_pbr(input, albedo, surface_uv, pbr_lightmap, weather, shared_frame, shared_pbr);
            base = float4(rend2_baked_color(albedo, pbr_lightmap, baked.diffuse_factor, baked.specular, pbr_settings.values.w != 0u), base.a);
            reflection_lighting = baked.ibl_radiance;
        }
    }

    if ((ENABLE_PBR && ENABLE_DELUXE && has_pbr_brdf_map && classic_flags == 0u
        && vertex_baked_pbr && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u)) {
        
        let vertex_lighting = djk_select(input.color.rgb, legacy_rgb_decode(input.color.rgb), pbr_settings.values.w != 0u);
        let baked = static_baked_pbr(input, albedo, surface_uv, vertex_lighting, weather, shared_frame, shared_pbr);
        base = float4(rend2_baked_color(albedo, vertex_lighting, baked.diffuse_factor, baked.specular, pbr_settings.values.w != 0u), base.a);
        reflection_lighting = baked.ibl_radiance;
    }

    
    
    
    if (((material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) != 0u)) {
        
        if ((ENABLE_BAKED_SUN_RELIGHT && (lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) != 0u)) {
            return float4(0.0, 0.0, 0.0, base.a);
        }
        return base;
    }

    
    
    
    if ((classic_lightmap_only && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && !has_lightmap)) {
        base = float4(djk_select(input.color.rgb, float3(1.0), classic_vertex_light), base.a);
    }

    
    
    
    if ((ENABLE_STATIC_BSP_AO && (camera.render_flags.y & 1u) != 0u && classic_flags == 0u
        && (material_tc_gen() == 1u || (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u || (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u))) {
        let static_ao = static_ao_visibility(input.sky_dir_ao.w, input.ocean_uv_m);
        base = float4(base.rgb * static_ao, base.a);
    }
    if ((ENABLE_PBR && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u)) {
        base = float4(base.rgb + reflection_probe_specular(input, albedo, surface_uv, weather, shared_frame, shared_pbr, reflection_lighting), base.a);
    }
    if (((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)) {
        
        
        if ((lighting_settings.runtime_sun_radiance.w < 0.5 && !static_sun_lightmap_receiver(input))) {
        let shadow_rgb = sun_shadow_transmission(input, input.world_normal);
        let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
        let sun_facing = max(dot(normalize(input.world_normal), -light_direction), 0.0);
        let shadow_strength = shadow_settings.params.z * sun_facing;
        base = float4(base.rgb * (float3(1.0) - shadow_strength * (float3(1.0) - shadow_rgb)), base.a);
        }
        
        
        if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 1.5)) {
            base = float4(base.rgb + voxel_probe_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
        if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) {
            if (cached_world_debug_mode() == 3u) return float4(cached_world_debug_coverage(input), base.a);
            return float4(cached_world_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
        if (ENABLE_CACHED_WORLD_GI && cached_world_grid().x != 0u) {
            base = float4(base.rgb + cached_world_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
        
        
        
        
        if ((ENABLE_VERTEX_DLIGHTS)) {
            base = float4(base.rgb + albedo * input.vertex_dlight, base.a);
        }
        if ((ENABLE_LEGACY_DLIGHTS)) {
            let projected_lighting = legacy_dynamic_light(input);
            base = float4(base.rgb + albedo * projected_lighting.diffuse_factor, base.a);
        }
        if (((material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u)) {
            
        } else if ((ENABLE_PBR && has_pbr_brdf_map)) {
            base = float4(base.rgb + clustered_dynamic_light_pbr(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        } else {
            let legacy_lighting = clustered_dynamic_light_legacy(input, weather);
            base = float4(base.rgb + albedo * legacy_lighting.diffuse_factor + legacy_lighting.wet_specular, base.a);
        }
    } else if ((explicit_lightmap_stage && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u)) {
        
        
        
        
        
        
        let stage_light = clustered_dynamic_light_legacy(input, weather);
        base = float4(base.rgb + stage_light.diffuse_factor, base.a);
    }
    if ((ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u)) {
        
        
        
        
        base = float4(max(base.rgb, albedo * lighting_settings.map_minlight.rgb), base.a);
    }
    if ((source_map_unbaked_receiver && !ENABLE_MAP_LIGHT_SIMULATION)) {
        
        
        
        
        
        base = float4(max(base.rgb, albedo), base.a);
    }
    if ((ENABLE_WEATHER_SURFACE && (wetness > 0.001 || puddle > 0.001))) {
        base = float4(base.rgb + weather_surface_coat(input, weather) + weather_sun_glint(input, weather), base.a);
    }
    if ((ENABLE_PBR && (material_flags() & MATERIAL_FLAG_EMISSIVE_MAP) != 0u)) {
        
        
        
        base = float4(base.rgb + textureSample(emissive_texture, base_sampler, surface_uv).rgb, base.a);
    }
    if ((authored_portal_sampled)) {
        
        
        
        let portal_range = max(material.vector_s.w, 0.001);
        let generated_alpha = clamp(distance(input.world_position,
            camera.camera_pos_time.xyz) / portal_range, 0.0, 1.0);
        let portal_alpha = clamp(base.a * generated_alpha, 0.0, 1.0);
        if (((material_flags_w() & MATERIAL_FLAG_PLANAR_SRC_ALPHA) != 0u)) {
            
            
            
            base = float4(base.rgb + authored_portal_sample.rgb * portal_alpha, 0.0);
        } else {
            
            base = float4(base.rgb + authored_portal_sample.rgb * (1.0 - portal_alpha), 1.0);
        }
    }
    if ((!ENABLE_SURFACE_DEFORMATION)) {
        return base;
    }
    return shade_surface_deformation(
        input.world_position,
        input.world_normal,
        material_flags_w(),
        material_tc_gen(),
        input.shell_kind,
        input.shell_coverage,
        base
    );
}


[shader("fragment")]
float4 fs_legacy_dlight_pass(VertexOut input, bool _front : SV_IsFrontFace) : SV_Target0 {
if ((input.legacy_dlight_bits == 0u || (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) == 0u || camera.render_flags.x != 0u)) {
        discard;
    }

    
    
    
    
    var contribution = openjk_projected_dlight_contribution(input);
    if ((dot(contribution, contribution) <= 1.0e-12)) {
        discard;
    }

    
    
    
    if ((ENABLE_LEGACY_FOG && !(ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        contribution *= 1.0 - legacy_separate_fog(input.world_position).a;
    }
    return float4(contribution, 0.0);
}


float4 legacy_additive_source(float4 source, float waveform, bool has_wave) {
if ((!has_wave)) {
        return source;
    }
    if ((waveform <= 0.0)) {
        return float4(float3(0.0), source.a);
    }
    
    
    
    let texel_linear = max(source.rgb / waveform, float3(0.0));
    let vertex_wave_byte = round(clamp(waveform, 0.0, 1.0) * 255.0) / 255.0;
    return float4(legacy_rgb_decode(legacy_rgb_encode(texel_linear) * vertex_wave_byte), source.a);
}


float4 encoded_world_output(float4 color) {
if ((LEGACY_WORLD_ENCODED_BLEND)) {
        return float4(legacy_rgb_encode(color.rgb), color.a);
    }
    return color;
}


float4 legacy_rgb_output(float4 color) {
if (((material_flags() & MATERIAL_FLAG_LEGACY_SRGB) != 0u && !encoded_modulation_stage())) {
        let has_wave = (material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if ((has_wave)) {
            wave = rgb_wave_glow(material.wave_funcs.x, material.wave_rgb, shader_stage_time());
        }
        let source = legacy_additive_source(color, wave, has_wave);
        if ((LEGACY_WORLD_ENCODED_BLEND)) {
            return float4(legacy_rgb_encode(source.rgb), source.a);
        }
        return source;
    }
    return encoded_world_output(color);
}


bool uses_legacy_constant_tint(uint flags_w) {
return LEGACY_WORLD_ENCODED_BLEND && !JK2_LEGACY_COLOR
        && (flags_w & MATERIAL_FLAG_LEGACY_CONSTANT_TINT) != 0u;
}


float4 legacy_constant_sample(float4 texel, float3 rgb, bool encoded_tint) {
if ((encoded_tint)) {
        
        
        let tint = floor(clamp(rgb, float3(0.0), float3(1.0)) * 255.0) / 255.0;
        return float4(legacy_rgb_decode(legacy_rgb_encode(texel.rgb) * tint), texel.a);
    }
    return texel;
}


bool encoded_modulation_stage() {
return (material_flags_w() & MATERIAL_FLAG_ENCODED_MODULATION) != 0u;
}


float4 legacy_encoded_modulate(float4 encoded_texel, float4 stage) {
let rgb = encoded_texel.rgb * clamp(stage.rgb, float3(0.0), float3(1.0));
    return float4(legacy_rgb_decode(rgb), encoded_texel.a * stage.a);
}


float4 base_texel_linear(float4 texel) {
if ((encoded_modulation_stage())) {
        return float4(legacy_rgb_decode(texel.rgb), texel.a);
    }
    return texel;
}


float3 legacy_rgb_encode(float3 value) {
let v = max(value, float3(0.0));
    return djk_select(1.055 * pow(v, float3(1.0 / 2.4)) - float3(0.055),
                  12.92 * v, v <= float3(0.0031308));
}


float3 legacy_rgb_decode(float3 value) {
let v = max(value, float3(0.0));
    return djk_select(pow((v + float3(0.055)) / 1.055, float3(2.4)),
                  v / 12.92, v <= float3(0.04045));
}


float3 jk2_fast_encode(float3 djk_linear) {
let x = clamp(djk_linear, float3(0.0), float3(1.0));
    let root = sqrt(x);
    let fourth = sqrt(root);
    let eighth = sqrt(fourth);
    let high = 0.662002687 * root + 0.684122060 * fourth
        - 0.323583601 * eighth - 0.022541147 * x;
    return djk_select(high, 12.92 * x, x <= float3(0.0031308));
}


float3 jk2_fast_decode(float3 encoded) {
let x = clamp(encoded, float3(0.0), float3(1.0));
    let high = 0.000945259493 + x * (0.032443209706 + x * (
        0.516486173775 + x * (0.700847650651 + x * (
        -0.409055501740 + x * (0.207285015737 - x * 0.048960661348)))));
    return djk_select(high, x / 12.92, x <= float3(0.04045));
}


float3 implicit_lightmap_rgb(float3 diffuse, float3 lightmap) {
if ((JK2_LEGACY_COLOR)) {
        return jk2_fast_decode(jk2_fast_encode(diffuse) * jk2_fast_encode(lightmap));
    }
    return diffuse * lightmap;
}


float4 classic_three_stage_rgb(VertexOut input, float4 shaded_base) {
let wake_uv = vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x));
    
    let diffuse = textureSample(base_texture, base_sampler, wake_uv).rgb;
    let lightmap = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb;
    let overlay_sample = textureSample(sky_rt, sky_sampler, wake_uv);
    
    let vertex_alpha = clamp(input.color.a * overlay_sample.a, 0.0, 1.0);
    let encoded = lerp(
        legacy_rgb_encode(diffuse) * legacy_rgb_encode(lightmap),
        legacy_rgb_encode(overlay_sample.rgb), vertex_alpha);
    
    
    
    
    let original_base = diffuse * lightmap;
    let extra_lighting = (shaded_base.rgb - original_base) * (1.0 - vertex_alpha);
    return float4(max(legacy_rgb_decode(encoded) + extra_lighting,
        float3(0.0)), 1.0);
}


[shader("fragment")]
float4 fs_legacy_srgb_three_stage(VertexOut input, bool front : SV_IsFrontFace) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if (((camera.render_flags.y & (1u << 23u)) != 0u)) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(),
        input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)))) {
        discard;
    }
    let shaded_base = shade_surface(input, front);
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded_base; }
    if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) { return shaded_base; }
    let result = apply_jump_shade(classic_three_stage_rgb(input, shaded_base), input.world_position);
    if ((ENABLE_LEGACY_FOG)) { return encoded_world_output(apply_legacy_fog(result, input.world_position)); }
    return encoded_world_output(result);
}


float additive_time(Material m) {
let elapsed = camera.camera_pos_time.w - m.params.w;
    return djk_select(elapsed, min(elapsed, m.vector_t.w), m.vector_t.w > 0.0);
}


float2 additive_transform_uv(float2 raw, Material m) {
var uv = raw;
    let time = additive_time(m);
    for (var i = 0u; i < 4u; i = i + 1u) {
        if ((i >= m.header.y)) { break; }
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if ((kind == 1u)) {
            let scroll = a.yz * time;
            uv += scroll - floor(scroll);
        } else if ((kind == 2u)) {
            uv *= a.yz;
        } else if ((kind == 3u)) {
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        } else if ((kind == 4u)) {
            uv = float2(uv.x * a.y + uv.y * a.z + a.w,
                           uv.x * b.x + uv.y * b.y + b.z);
        }
    }
    return uv;
}


float2 additive_untransform_uv(float2 modified, Material m) {
var uv = modified;
    let time = additive_time(m);
    for (var j = 0u; j < 4u; j = j + 1u) {
        if ((j >= m.header.y)) { break; }
        let i = m.header.y - 1u - j;
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if ((kind == 1u)) {
            let scroll = a.yz * time;
            uv -= scroll - floor(scroll);
        } else if ((kind == 2u)) {
            uv /= a.yz;
        } else if ((kind == 3u)) {
            let radians = a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        } else if ((kind == 4u)) {
            let determinant = a.y * b.y - a.z * b.x;
            let p = uv - float2(a.w, b.z);
            uv = float2((p.x * b.y - p.y * a.z) / determinant,
                           (p.y * a.y - p.x * b.x) / determinant);
        }
    }
    return uv;
}


AdditiveVertexOut additive_vertex_output(VertexOut base, uint count) {
AdditiveVertexOut djk_out = (AdditiveVertexOut)0;
    djk_out.clip_position = base.clip_position;
    djk_out.uv = base.uv;
    djk_out.color = base.color;
    djk_out.world_position = base.world_position;
    djk_out.world_normal = base.world_normal;
    djk_out.lightmap_uv = base.lightmap_uv;
    djk_out.shell_kind = base.shell_kind;
    djk_out.shell_coverage = base.shell_coverage;
    let raw_uv = additive_untransform_uv(base.uv, djk_value_material());
    djk_out.additive_uv1 = additive_transform_uv(raw_uv, djk_value_additive_stage1());
    djk_out.additive_uv2 = float2(0.0);
    if ((count == 3u)) {
        djk_out.additive_uv2 = additive_transform_uv(raw_uv, djk_value_additive_stage2());
    }
    return djk_out;
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused2(VertexIn input, uint instance_index : SV_InstanceID) {
return additive_vertex_output(world_vertex(input, instance_index, 0xffffffffu), 2u);
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused3(VertexIn input, uint instance_index : SV_InstanceID) {
return additive_vertex_output(world_vertex(input, instance_index, 0xffffffffu), 3u);
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused2_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return additive_vertex_output(world_vertex(input, instance_index, legacy_dlight_surface_id), 2u);
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused3_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return additive_vertex_output(world_vertex(input, instance_index, legacy_dlight_surface_id), 3u);
}


float4 additive_stage_tint(Material m, float4 vertex_color, bool encoded_tint) {
var color = float4(djk_select(m.color.rgb, float3(1.0), encoded_tint), m.color.a);
    if (((m.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
        color = float4(color.rgb * vertex_color.rgb, color.a);
    } else if (((m.header.z & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u)) {
        color = float4(color.rgb * (float3(1.0) - vertex_color.rgb), color.a);
    }
    if (((m.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        color.a *= vertex_color.a;
    } else if (((m.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        color.a *= (1.0 - vertex_color.a);
    }
    if (((m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u)) {
        let wave = rgb_wave_color(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        color = float4(float3(wave), color.a);
    }
    if (((m.header.z & MATERIAL_FLAG_ALPHA_WAVE) != 0u)) {
        color.a = clamp(wave_value(m.wave_funcs.y, m.wave_alpha, additive_time(m)), 0.0, 1.0);
    }
    if (((m.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { color = float4(color.rgb * vertex_color.rgb, color.a); }
    return color;
}


float4 additive_weighted_sample(float4 texel, Material m, float4 vertex_color, float3 sky_gain, bool texel_encoded) {
float4 djk_sample = (float4)0;
    if (((m.header.w & MATERIAL_FLAG_ENCODED_MODULATION) != 0u)) {
        
        var encoded = texel.rgb;
        if ((!texel_encoded)) { encoded = legacy_rgb_encode(texel.rgb); }
        let tint = additive_stage_tint(m, vertex_color, false);
        djk_sample = float4(encoded * clamp(tint.rgb, float3(0.0), float3(1.0)), texel.a * tint.a);
        let sky = (m.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u;
        
        if ((sky || !LEGACY_WORLD_ENCODED_BLEND)) {
            djk_sample = float4(legacy_rgb_decode(djk_sample.rgb), djk_sample.a);
            if ((sky)) { djk_sample = float4(djk_sample.rgb * sky_gain, djk_sample.a); }
            if ((LEGACY_WORLD_ENCODED_BLEND)) { djk_sample = float4(legacy_rgb_encode(djk_sample.rgb), djk_sample.a); }
        }
    } else {
    var linear_texel = texel;
    if ((texel_encoded)) { linear_texel = float4(legacy_rgb_decode(texel.rgb), texel.a); }
    let encoded_tint = uses_legacy_constant_tint(m.header.w);
    djk_sample = legacy_constant_sample(linear_texel, m.color.rgb, encoded_tint) * additive_stage_tint(m, vertex_color, encoded_tint);
    if (((m.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u)) {
        djk_sample = float4(djk_sample.rgb * sky_gain, djk_sample.a);
    }
    if (((m.header.z & MATERIAL_FLAG_LEGACY_SRGB) != 0u)) {
        let has_wave = (m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if ((has_wave)) {
            wave = rgb_wave_glow(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        }
        djk_sample = legacy_additive_source(djk_sample, wave, has_wave);
    }
    
    if ((LEGACY_WORLD_ENCODED_BLEND)) {
        djk_sample = float4(legacy_rgb_encode(djk_sample.rgb), djk_sample.a);
    }
    }
    
    
    
    
    let weight = djk_select(djk_sample.a, 1.0, (m.header.w & MATERIAL_FLAG_ADDITIVE_ONE) != 0u);
    return float4(djk_sample.rgb * weight, djk_sample.a * weight);
}


float4 additive_fused_contributions(AdditiveVertexOut input, uint count) {
var overlay_sky_gain = float3(1.0);
    if ((ENABLE_BAKED_SUN_RELIGHT && (lighting_settings.baked_sun_debug_mode.w & (1u << 8u)) != 0u
        && ((material.header.w | additive_stage1.header.w | additive_stage2.header.w) & MATERIAL_FLAG_SKY_OVERLAY) != 0u)) {
        overlay_sky_gain = baked_sky_overlay_gain(input.lightmap_uv);
    }
    let base = textureSample(base_texture, base_sampler, vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x)));
    var total = additive_weighted_sample(base, djk_value_material(), input.color, overlay_sky_gain, encoded_modulation_stage());
    
    
    
    
    let uv1 = vanilla_wake_uv(input.additive_uv1, vanilla_wake_slope(input.world_position, additive_stage1.header.w, additive_stage1.header.z, additive_stage1.header.x));
    if (((additive_stage1.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u)) {
        total += additive_weighted_sample(textureSample(sky_rt, additive_clamp_sampler, uv1), djk_value_additive_stage1(), input.color, overlay_sky_gain, false);
    } else {
        total += additive_weighted_sample(textureSample(sky_rt, detail_sampler, uv1), djk_value_additive_stage1(), input.color, overlay_sky_gain, false);
    }
    if ((count >= 3u)) {
        let uv2 = vanilla_wake_uv(input.additive_uv2, vanilla_wake_slope(input.world_position, additive_stage2.header.w, additive_stage2.header.z, additive_stage2.header.x));
        if (((additive_stage2.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u)) {
            total += additive_weighted_sample(textureSample(sky_bk, additive_clamp_sampler, uv2), djk_value_additive_stage2(), input.color, overlay_sky_gain, false);
        } else {
            total += additive_weighted_sample(textureSample(sky_bk, detail_sampler, uv2), djk_value_additive_stage2(), input.color, overlay_sky_gain, false);
        }
    }
    return total;
}


[shader("fragment")]
float4 fs_additive_fused2(AdditiveVertexOut input, bool front : SV_IsFrontFace) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(),
        input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)))) { discard; }
    return additive_fused_contributions(input, 2u);
}


[shader("fragment")]
float4 fs_additive_fused3(AdditiveVertexOut input, bool front : SV_IsFrontFace) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy, (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)))) { discard; }
    return additive_fused_contributions(input, 3u);
}


float4 promoted_glass(VertexOut input, bool front) {
let to_eye = normalize(camera.camera_pos_time.xyz - input.world_position);
    let facing = abs(dot(normalize(input.world_normal), to_eye));
    let f0 = clamp(material.ocean_color.a, 0.02, 0.18);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
    return float4(lerp(float3(0.65), material.ocean_color.rgb, 0.35), 0.08 + 0.55 * fresnel);
}


float4 hybrid_rendered_mesh_debug(VertexOut input) {
let delta = input.world_position.y - camera.camera_pos_time.y;
    if ((abs(delta) <= 8.0)) { return float4(1.0, 0.82, 0.02, 1.0); }
    if ((delta > 0.0)) { return float4(0.02, 0.92, 0.19, 1.0); }
    return float4(0.98, 0.08, 0.08, 1.0);
}


float4 competitive_one_stage(float2 uv) {
let djk_flat = (camera.render_flags.y & (1u << 25u)) != 0u;
    var sample_color = float4(1.0);
    if ((!djk_flat || ENABLE_ALPHA_TEST)) {
        sample_color = base_texel_linear(textureSample(base_texture, base_sampler, uv));
    }
    if ((ENABLE_ALPHA_TEST && material_alpha_rejects(sample_color.a * material.color.a))) {
        discard;
    }
    if ((djk_flat)) {
        return float4(0.72, 0.78, 0.81, 1.0);
    }
    return float4(sample_color.rgb, sample_color.a * material.color.a);
}


float4 competitive_one_stage_lit(float2 uv, float2 lm_uv, float4 vertex_color) {
let texel = base_texel_linear(textureSample(base_texture, base_sampler, uv));
    let alpha = texel.a * material.color.a;
    if ((ENABLE_ALPHA_TEST && material_alpha_rejects(alpha))) {
        discard;
    }
    let classic = djk_select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let fullbright = (classic & CLASSIC_FULLBRIGHT) != 0u;
    let vertex_lit = (classic & CLASSIC_VERTEX_LIGHT) != 0u;
    let debug_lightmap = (classic & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let flags = material_flags();
    let has_lightmap = (flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u;
    var light = float3(1.0);
    if ((!fullbright)) {
        if ((vertex_lit)) {
            light = djk_select(vertex_color.rgb, float3(1.0), debug_lightmap);
        } else if ((has_lightmap && lm_uv.x >= 0.0)) {
            light = textureSample(lightmap_texture, lightmap_sampler, lm_uv).rgb;
        } else if (((flags & MATERIAL_FLAG_VERTEX_LIT) != 0u)) {
            
            light = vertex_color.rgb;
        }
    }
    
    
    
    let source_is_lightmap = (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    if ((debug_lightmap)) {
        return float4(light, alpha);
    }
    return float4(texel.rgb * djk_select(light, float3(1.0), source_is_lightmap), alpha);
}


[shader("fragment")]
float4 fs_main(VertexOut input, bool front : SV_IsFrontFace) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if (((camera.render_flags.y & (1u << 23u)) != 0u)) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    ))) {
        discard;
    }
    
    if ((input.ocean_vertex >= 1.0 && ocean.appearance_b.w >= 8.0)) {
        return hybrid_rendered_mesh_debug(input);
    }
    
    if (((material_flags_w() & MATERIAL_FLAG_GLASS) != 0u)) {
        return promoted_glass(input, front);
    }
    let shaded = shade_surface(input, front);
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded; }
    if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        return shaded;
    }
    return legacy_rgb_output(apply_jump_shade(shaded, input.world_position));
}


[shader("fragment")]
float4 fs_main_legacy_fog(VertexOut input, bool front : SV_IsFrontFace) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if (((camera.render_flags.y & (1u << 23u)) != 0u)) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    ))) {
        discard;
    }
    
    if ((input.ocean_vertex >= 1.0 && ocean.appearance_b.w >= 8.0)) {
        return hybrid_rendered_mesh_debug(input);
    }
    
    if (((material_flags_w() & MATERIAL_FLAG_GLASS) != 0u)) {
        return promoted_glass(input, front);
    }
    let shaded = shade_surface(input, front);
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded; }
    if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        return shaded;
    }
    return legacy_rgb_output(apply_legacy_fog(apply_jump_shade(shaded, input.world_position), input.world_position));
}


[shader("fragment")]
float4 fs_legacy_fog_pass(VertexOut input, bool _front : SV_IsFrontFace) : SV_Target0 {
if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        discard;
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    ))) {
        discard;
    }
    let fog = legacy_separate_fog(input.world_position);
    
    if ((legacy_fog.values.w >= 1.5)) {
        return encoded_world_output(legacy_fog_dither_alpha(fog, input.clip_position.xy));
    }
    return encoded_world_output(fog);
}


[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
return float4(0.0, 1.0, 0.0, 1.0);
}


float weather_hash12(float2 p) {
let p3 = frac(float3(p.x, p.y, p.x) * 0.1031);
    let q = p3 + float3(dot(p3, p3.yzx + float3(33.33)));
    return frac((q.x + q.y) * q.z);
}


float2 weather_hash22(float2 p) {
return float2(
        weather_hash12(p + float2(17.17, 3.11)),
        weather_hash12(p + float2(5.73, 41.91))
    );
}


float weather_value_noise(float2 p) {
let cell = floor(p);
    let f = frac(p);
    let u = f * f * f * (f * (f * 6.0 - float2(15.0)) + float2(10.0));
    let n00 = weather_hash12(cell);
    let n10 = weather_hash12(cell + float2(1.0, 0.0));
    let n01 = weather_hash12(cell + float2(0.0, 1.0));
    let n11 = weather_hash12(cell + float2(1.0, 1.0));
    return lerp(lerp(n00, n10, u.x), lerp(n01, n11, u.x), u.y);
}


float weather_relief(float2 world_xz) {
let rotation = float2x2(0.8, 0.6, -0.6, 0.8);
    var p = world_xz / 210.0;
    let n0 = weather_value_noise(p);
    p = mul(p, rotation) * 2.37 + float2(17.3, 5.1);
    let n1 = weather_value_noise(p);
    p = mul(p, rotation) * 2.41 + float2(3.7, 11.9);
    let n2 = weather_value_noise(p);
    return 0.62 * n0 + 0.26 * n1 + 0.12 * n2;
}


float weather_puddle_cluster(float2 world_xz) {
return weather_value_noise(world_xz / 900.0 + float2(31.7, 7.3));
}


WeatherField weather_default_field() {
WeatherField field = (WeatherField)0;
    field.exposure = 1.0;
    field.flat_area = 0.0;
    field.basin = 0.0;
    return field;
}


float weather_exposure_from_cover(float cover_y, float surface_y) {
if ((cover_y <= WEATHER_NO_COVER)) {
        return 1.0;
    }
    return 1.0 - smoothstep(6.0, 24.0, cover_y - surface_y);
}


float4 weather_field_load(Texture2D<float4> field, int2 texel) {
let dims = textureDimensions(field);
    let last = int2(int(dims.x) - 1, int(dims.y) - 1);
    return textureLoad(field, clamp(texel, int2(0), last), 0);
}


float weather_slope_slack(float normal_y, float texel_units) {
let ny = clamp(normal_y, 0.0, 1.0);
    if ((ny < 0.25)) {
        return 0.0;
    }
    let tangent = sqrt(max(1.0 - ny * ny, 0.0)) / ny;
    return min(tangent * texel_units * 1.5, 40.0);
}


float4 weather_shelter_load(Texture2D<float4> field, int2 texel) {
let dims = textureDimensions(field, 1);
    let last = int2(int(dims.x) - 1, int(dims.y) - 1);
    return textureLoad(field, clamp(texel, int2(0), last), 1);
}


float weather_shelter_window(float4 stats, float cover_y) {
let beneath_all = smoothstep(6.0, 24.0, stats.y - cover_y);
    let beneath_some = smoothstep(6.0, 24.0, stats.x - cover_y);
    return lerp(stats.z, 1.0, beneath_all) * beneath_some;
}


WeatherField weather_sample_field(Texture2D<float4> field, float3 world, float2 min_xz, float2 inverse_extent, float normal_y) {
var result = weather_default_field();
    let uv = (world.xz - min_xz) * inverse_extent;
    if ((any(uv <= float2(0.0)) || any(uv >= float2(1.0)))) {
        return result;
    }
    let dims = float2(textureDimensions(field));
    let position = uv * dims - float2(0.5);
    let base = int2(floor(position));
    let blend = frac(position);

    let s00 = weather_field_load(field, base);
    let s10 = weather_field_load(field, base + int2(1, 0));
    let s01 = weather_field_load(field, base + int2(0, 1));
    let s11 = weather_field_load(field, base + int2(1, 1));

    let cover_y = world.y + weather_slope_slack(normal_y, 1.0 / max(inverse_extent.x * dims.x, 1.0e-6));
    let e00 = weather_exposure_from_cover(s00.x, cover_y);
    let e10 = weather_exposure_from_cover(s10.x, cover_y);
    let e01 = weather_exposure_from_cover(s01.x, cover_y);
    let e11 = weather_exposure_from_cover(s11.x, cover_y);
    result.exposure = lerp(lerp(e00, e10, blend.x), lerp(e01, e11, blend.x), blend.y);

    if ((textureNumLevels(field) > 1u)) {
        
        
        let soft_cover_y = world.y + weather_slope_slack(normal_y, 32.0);
        let shelter_position = uv * float2(textureDimensions(field, 1)) - float2(0.5);
        let shelter_base = int2(floor(shelter_position));
        let shelter_blend = frac(shelter_position);
        let w00 = weather_shelter_window(weather_shelter_load(field, shelter_base), soft_cover_y);
        let w10 = weather_shelter_window(weather_shelter_load(field, shelter_base + int2(1, 0)), soft_cover_y);
        let w01 = weather_shelter_window(weather_shelter_load(field, shelter_base + int2(0, 1)), soft_cover_y);
        let w11 = weather_shelter_window(weather_shelter_load(field, shelter_base + int2(1, 1)), soft_cover_y);
        let shelter = lerp(lerp(w00, w10, shelter_blend.x), lerp(w01, w11, shelter_blend.x), shelter_blend.y);
        result.exposure = min(result.exposure, 1.0 - clamp(shelter * WEATHER_SHELTER_GAIN, 0.0, 1.0));
    }

    let m00 = 1.0 - smoothstep(6.0, 20.0, abs(s00.y - world.y));
    let m10 = 1.0 - smoothstep(6.0, 20.0, abs(s10.y - world.y));
    let m01 = 1.0 - smoothstep(6.0, 20.0, abs(s01.y - world.y));
    let m11 = 1.0 - smoothstep(6.0, 20.0, abs(s11.y - world.y));
    result.flat_area = lerp(
        lerp(s00.z * m00, s10.z * m10, blend.x),
        lerp(s01.z * m01, s11.z * m11, blend.x),
        blend.y
    );
    result.basin = lerp(
        lerp(s00.w * m00, s10.w * m10, blend.x),
        lerp(s01.w * m01, s11.w * m11, blend.x),
        blend.y
    );
    return result;
}


WeatherPuddle weather_puddle_shape(WeatherField field, float2 world_xz, float accumulation, float scatter_amount) {
WeatherPuddle puddle = (WeatherPuddle)0;
    puddle.coverage = 0.0;
    puddle.depth = 0.0;
    puddle.damp = 0.0;

    var level = 0.0;
    if ((field.basin > 0.001)) {
        level = field.basin * (0.14 + 1.6 * accumulation);
    }
    if ((field.flat_area > 0.02 && scatter_amount > 0.01)) {
        let eligibility = smoothstep(0.05, 0.6, field.flat_area);
        let amount = sqrt(smoothstep(0.0, 1.0, scatter_amount));
        let cluster = weather_puddle_cluster(world_xz);
        let scatter_level = amount * (0.235 + 0.15 * accumulation + (cluster - 0.5) * 0.14);
        level = max(level, scatter_level * eligibility);
    }
    if ((level <= 0.001)) {
        return puddle;
    }

    let submerged = level - weather_relief(world_xz);
    
    
    
    
    
    
    
    
    
    
    
    puddle.coverage = smoothstep(0.0, 0.055, submerged);
    puddle.depth = clamp(submerged / 0.10, 0.0, 1.0);
    
    
    puddle.damp = smoothstep(-0.18, 0.0, submerged);
    return puddle;
}


float2 weather_ripple_ring(float2 world_xz, float time_seconds, float2 uv_offset, float phase_offset, float cell_size) {
let uv = world_xz / cell_size + uv_offset;
    let cell = floor(uv);
    let local = frac(uv);
    let random = weather_hash22(cell + uv_offset * 19.0);
    
    
    let centre = float2(0.30) + random * 0.40;
    let delta = local - centre;
    let dist = max(length(delta), 0.001);
    
    
    
    let age = frac(time_seconds * (0.52 * 96.0 / cell_size) + phase_offset
        + weather_hash12(cell + uv_offset * 31.0));
    let radius = lerp(0.03, 0.27, age);
    let behind = radius - dist;
    let packet = smoothstep(-0.03, 0.02, behind) * (1.0 - smoothstep(0.10, 0.30, behind));
    let birth = smoothstep(0.0, 0.06, age);
    let fade = 1.0 - smoothstep(0.55, 1.0, age);
    return (delta / dist) * (cos(behind * 46.0) * packet * birth * fade);
}


float2 weather_capillary_gradient(float2 world_xz, float time_seconds, float2 wind, float rain_strength) {
let shimmer = float2(
        sin(world_xz.x * 0.092 + world_xz.y * 0.037 + time_seconds * 2.7)
            + 0.55 * sin(world_xz.y * 0.121 - time_seconds * 3.2),
        cos(world_xz.y * 0.086 - world_xz.x * 0.031 - time_seconds * 2.9)
            + 0.50 * cos(world_xz.x * 0.115 + time_seconds * 3.5)
    ) * (0.07 * rain_strength);

    let speed = length(wind);
    let drive = clamp(speed / 500.0, 0.0, 1.0);
    if ((drive <= 0.001)) {
        return shimmer;
    }
    let direction = wind / speed;
    let along = dot(world_xz, direction);
    let across = dot(world_xz, float2(-direction.y, direction.x));
    let phase = along * 0.16 - time_seconds * (2.0 + 5.0 * drive)
        + sin(across * 0.05 + time_seconds * 0.3) * 1.5;
    let chop = 0.6 * cos(phase)
        + 0.4 * cos(along * 0.23 - time_seconds * (3.2 + 7.0 * drive) + across * 0.11);
    return shimmer + direction * (chop * (0.03 + 0.20 * drive));
}


float2 weather_water_gradient(float2 world_xz, float time_seconds, float rain_strength, float2 wind, float detail) {
let weights = clamp(
        (float4(rain_strength) - float4(0.0, 0.25, 0.50, 0.75)) * 4.0,
        float4(0.0),
        float4(1.0)
    );
    var rings = float2(0.0);
    if ((weights.x > 0.0)) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.25,  0.00), 0.00, 30.0) * weights.x;
    }
    if ((weights.y > 0.0)) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2(-0.55,  0.30), 0.31, 26.0) * weights.y;
    }
    if ((weights.z > 0.0)) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.60,  0.85), 0.57, 34.0) * weights.z;
    }
    if ((weights.w > 0.0)) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.50, -0.75), 0.79, 22.0) * weights.w;
    }
    
    
    let fine = clamp((rain_strength - 0.06) * 2.4, 0.0, 1.0) * clamp(detail, 0.0, 1.0);
    if ((fine > 0.001)) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.13,  0.41), 0.17, 16.0) * (fine * 0.55);
        rings += weather_ripple_ring(world_xz, time_seconds, float2(-0.37, -0.22), 0.63, 13.0) * (fine * 0.45);
    }
    return rings + weather_capillary_gradient(world_xz, time_seconds, wind, rain_strength);
}


float3 weather_water_normal(float2 gradient, float gain) {
return normalize(float3(-gradient.x * gain, 1.0, -gradient.y * gain));
}


float weather_wake_kind_scale(float kind) {
if ((kind > 1.5)) {
        return 1.7;
    }
    if ((kind > 0.5)) {
        return 0.55;
    }
    return 1.0;
}


float water_fresnel(float cos_theta, float roughness) {
let curve = pow(1.0 - clamp(cos_theta, 0.0, 1.0), 5.0 * exp(-2.69 * roughness))
        / (1.0 + 22.7 * pow(roughness, 1.5));
    return lerp(curve, 1.0, 0.02);
}


float water_ggx_distribution(float n_dot_h, float alpha) {
let a2 = alpha * alpha;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(WEATHER_PI * d * d, 1.0e-6);
}


float water_smith_visibility(float n_dot_l, float n_dot_v, float alpha) {
let a2 = alpha * alpha;
    let gv = n_dot_l * sqrt(n_dot_v * n_dot_v * (1.0 - a2) + a2);
    let gl = n_dot_v * sqrt(n_dot_l * n_dot_l * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1.0e-5);
}


float water_specular(float3 normal, float3 view_direction, float3 light_direction, float roughness) {
let n_dot_l = max(dot(normal, light_direction), 0.0);
    if ((n_dot_l <= 0.0)) {
        return 0.0;
    }
    let n_dot_v = max(dot(normal, view_direction), 1.0e-3);
    let half_vector = normalize(light_direction + view_direction);
    let alpha = max(roughness * roughness, 0.002);
    
    
    let grazing = 1.0 - max(dot(half_vector, view_direction), 0.0);
    let grazing2 = grazing * grazing;
    let fresnel = 0.02 + 0.98 * grazing2 * grazing2 * grazing;
    return water_ggx_distribution(max(dot(normal, half_vector), 0.0), alpha)
        * water_smith_visibility(n_dot_l, n_dot_v, alpha)
        * fresnel * n_dot_l;
}


float2 weather_wake_gradient(float3 world) {
let count = min(uint(weather_surface.wake_info.x), 24u);
    var gradient = float2(0.0);
    if ((count == 0u)) {
        return gradient;
    }
    let lifetime = max(weather_surface.wake_info.y, 0.01);
    let full_radius = weather_surface.wake_info.z * lifetime * 0.5;
    let now = weather_surface.wake_info.w;
    for (var i = 0u; i < count; i = i + 1u) {
        let position = weather_surface.wake_a[i];
        let shape = weather_surface.wake_b[i];
        let age = now - position.w;
        if ((age < 0.0 || age > lifetime || abs(world.y - position.y) > 24.0)) {
            continue;
        }
        let scale = weather_wake_kind_scale(shape.w);
        let progress = age / lifetime;
        let ease = 1.0 - (1.0 - progress) * (1.0 - progress);
        let radius = full_radius * scale * ease;
        let offset = world.xz - position.xz;
        let squared = dot(offset, offset);
        let reach = radius + 6.0;
        if ((squared > reach * reach)) {
            continue;
        }
        let dist = max(sqrt(squared), 0.001);
        let behind = radius - dist;
        let wavelength = 16.0 * sqrt(scale);
        let packet = smoothstep(-3.0, 2.0, behind)
            * (1.0 - smoothstep(wavelength * 1.2, wavelength * 3.2, behind));
        let fade = 1.0 - progress;
        let envelope = shape.x * fade * fade * smoothstep(0.0, 0.05, progress);
        gradient += (offset / dist) * (cos(behind * 6.28318530718 / wavelength) * packet * envelope * 2.6);
    }
    return gradient;
}


float weather_material_gloss_response() {
let material_kind = (material.header.w & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT;
    if ((material_kind == 5u || material_kind == 6u || material_kind == 14u
        || material_kind == 19u || material_kind == 20u || material_kind == 21u
        || material_kind == 22u || material_kind == 27u)) { return 0.28; }
    if ((material_kind == 7u || material_kind == 8u || material_kind == 9u || material_kind == 17u)) { return 0.46; }
    if ((material_kind == 3u || material_kind == 4u || material_kind == 10u
        || material_kind == 12u || material_kind == 15u || material_kind == 18u
        || material_kind == 25u || material_kind == 26u || material_kind == 29u
        || material_kind == 30u || material_kind == 31u)) { return 1.0; }
    return 0.78;
}


float3 weather_facet_normal(float3 world, float3 shading) {
let facet = cross(ddx(world), ddy(world));
    let facet_length = length(facet);
    if ((facet_length < 1.0e-9)) {
        return shading;
    }
    let unit_facet = facet / facet_length;
    return djk_select(-unit_facet, unit_facet, dot(unit_facet, shading) >= 0.0);
}


WeatherSurfaceResponse weather_surface_response(VertexOut input) {
WeatherSurfaceResponse result = (WeatherSurfaceResponse)0;
    result.wetness = 0.0;
    result.puddle = 0.0;
    result.depth = 0.0;
    result.rim = 0.0;
    result.runoff = 0.0;
    result.runoff_tilt = 0.0;
    result.water_normal = float3(0.0, 1.0, 0.0);
    if ((!ENABLE_WEATHER_SURFACE
        || (material.header.z & MATERIAL_FLAG_DYNAMIC_RECEIVER) == 0u
        || (weather_surface.amount_distance.x <= 0.001 && weather_surface.puddle.x <= 0.001))) {
        return result;
    }

    let world = input.world_position;
    let distance_to_surface = length(world - camera.camera_pos_time.xyz);
    let fade_start = weather_surface.film_fade.x;
    let distance_weight = 1.0 - smoothstep(
        fade_start,
        max(weather_surface.film_fade.y, fade_start + 1.0),
        distance_to_surface
    );

    let normal = normalize(input.world_normal);
    let normal_y = normal.y;
    
    
    
    let facet_normal = weather_facet_normal(world, normal);

    var field = weather_default_field();
    if ((weather_surface.occlusion_size.z != 0u)) {
        field = weather_sample_field(
            weather_occlusion_height,
            world,
            weather_surface.occlusion_uv.xy,
            weather_surface.occlusion_uv.zw,
            normal_y
        );
    }

    let orientation = smoothstep(-0.45, 0.12, normal_y);
    var wetness = clamp(weather_surface.amount_distance.x * weather_surface.amount_distance.w
        * distance_weight * field.exposure * orientation, 0.0, 1.0);

    
    
    
    let upright = smoothstep(0.75, 0.95, normal_y);

    let accumulation = clamp(weather_surface.puddle.x, 0.0, 1.0);
    if ((accumulation > 0.001 && field.exposure > 0.001)) {
        let shape = weather_puddle_shape(field, world.xz, accumulation, weather_surface.look.x);
        
        
        
        let coverage = shape.coverage * field.exposure * upright;
        result.puddle = coverage;
        result.depth = shape.depth;
        result.rim = shape.damp * (1.0 - coverage) * field.exposure * upright;
        
        
        wetness = max(wetness, max(coverage * 0.96, shape.damp * field.exposure * upright * 0.85));
        if ((coverage > 0.001)) {
            
            
            
            
            
            
            
            let detail = weather_surface.look.z
                * (1.0 - smoothstep(1200.0, 2800.0, distance_to_surface));
            let gradient = (weather_water_gradient(
                world.xz,
                weather_surface.puddle.y,
                clamp(weather_surface.puddle.z, 0.0, 1.0),
                weather_surface.wind.xy,
                detail
            ) + weather_wake_gradient(world)) * smoothstep(0.0, 0.5, shape.depth);
            result.water_normal = weather_water_normal(gradient, lerp(0.07, 0.11, detail));
        }
    }

    
    
    
    
    
    
    let falling = clamp(weather_surface.puddle.z, 0.0, 1.0);
    
    let runoff_detail = 1.0 - smoothstep(1800.0, 3600.0, distance_to_surface);
    
    
    
    
    
    
    let runoff_presence =
        smoothstep(0.03, 0.35, (1.0 - upright) * falling * wetness * runoff_detail);
    if ((runoff_presence > 0.004)) {
        
        
        let gravity = float3(0.0, -1.0, 0.0);
        let along = gravity - facet_normal * dot(gravity, facet_normal);
        let along_length = length(along);
        if ((along_length > 0.05)) {
            let flow = along / along_length;
            let across = cross(facet_normal, flow);
            
            
            
            
            let along_coordinate =
                dot(world, flow) - weather_surface.puddle.y * WEATHER_RUNOFF_SPEED;
            let across_coordinate =
                dot(world, across) + sin(along_coordinate * 0.013) * 5.0;
            let p = float2(
                across_coordinate / WEATHER_RUNOFF_ACROSS,
                along_coordinate / WEATHER_RUNOFF_ALONG
            );
            
            
            
            
            
            let left = weather_value_noise(p - float2(WEATHER_RUNOFF_SAMPLE, 0.0));
            let right = weather_value_noise(p + float2(WEATHER_RUNOFF_SAMPLE, 0.0));
            
            
            
            
            
            
            var ridge = smoothstep(0.56, 0.74, (left + right) * 0.5);
            
            
            let fine = weather_value_noise(float2(
                p.x * WEATHER_RUNOFF_FINE,
                (dot(world, flow)
                    - weather_surface.puddle.y * WEATHER_RUNOFF_SPEED * WEATHER_RUNOFF_FINE_SPEED)
                    / WEATHER_RUNOFF_FINE_ALONG
            ));
            ridge = ridge * (1.0 - WEATHER_RUNOFF_FINE_GAIN * runoff_detail * (1.0 - fine));
            result.runoff = ridge * runoff_presence;
            result.runoff_tilt = (right - left) * WEATHER_RUNOFF_TILT * runoff_presence;
        }
    }

    result.wetness = wetness;
    return result;
}


float weather_material_porosity() {
let material_kind = (material.header.w & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT;
    
    
    if ((material_kind == 3u || material_kind == 4u || material_kind == 10u
        || material_kind == 12u || material_kind == 15u || material_kind == 18u
        || material_kind == 24u || material_kind == 25u || material_kind == 26u
        || material_kind == 29u || material_kind == 30u || material_kind == 31u)) { return 0.15; }
    
    
    
    if ((material_kind == 1u || material_kind == 2u || material_kind == 7u
        || material_kind == 8u || material_kind == 9u || material_kind == 11u
        || material_kind == 17u || material_kind == 19u || material_kind == 21u
        || material_kind == 22u || material_kind == 23u || material_kind == 27u
        || material_kind == 28u)) { return 1.0; }
    
    
    return 0.6;
}


float weather_water_like(WeatherSurfaceResponse weather) {
return max(weather.puddle, clamp(weather.runoff, 0.0, 1.0));
}


float3 weather_wet_albedo(float3 dry, WeatherSurfaceResponse weather) {
let porosity = weather_material_porosity();
    let soak = clamp(weather.wetness, 0.0, 1.0);
    var darkening = 1.0 - 0.52 * porosity * soak;
    
    darkening *= 1.0 - 0.22 * porosity * clamp(weather.puddle + weather.rim * 0.5, 0.0, 1.0);
    
    
    
    
    
    
    
    
    
    darkening *= 1.0 - 0.34 * lerp(0.65, 1.0, porosity) * clamp(weather.runoff, 0.0, 1.0);
    return dry * max(darkening, 0.08);
}


float weather_ripple_relief(WeatherSurfaceResponse weather) {
if ((weather.puddle <= 0.001)) {
        return 1.0;
    }
    let toward_light = -weather_surface.sun_direction.xz;
    let light_length = length(toward_light);
    if ((light_length < 0.05)) {
        return 1.0;
    }
    let slope = dot(weather.water_normal.xz, toward_light / light_length);
    return 1.0 + clamp(slope * 2.6, -0.32, 0.32) * smoothstep(0.05, 0.85, weather.puddle);
}


float3 weather_water_depth_tint(WeatherSurfaceResponse weather) {
if ((weather_surface.look.z < 0.5)) {
        return float3(1.0);
    }
    return lerp(float3(1.0), float3(0.78, 0.88, 1.0), weather.puddle * weather.depth);
}


float weather_wet_roughness(float dry_roughness, WeatherSurfaceResponse weather) {
if ((!ENABLE_WEATHER_SURFACE)) {
        return clamp(dry_roughness, 0.01, 1.0);
    }
    let gloss_amount = pow(clamp(weather.wetness, 0.0, 1.0), 1.35);
    let film_roughness = lerp(dry_roughness, max(0.12, dry_roughness * 0.28),
        gloss_amount * weather_material_gloss_response());
    
    
    var wet = lerp(film_roughness, 0.012, smoothstep(0.05, 0.80, weather.puddle));
    
    
    
    
    
    
    wet = lerp(wet, min(wet, 0.06), clamp(weather.runoff, 0.0, 1.0));
    return clamp(wet, 0.01, 1.0);
}


float3 weather_runoff_normal(float3 n, WeatherSurfaceResponse weather) {
if ((weather.runoff_tilt == 0.0)) {
        return n;
    }
    let gravity = float3(0.0, -1.0, 0.0);
    let along = gravity - n * dot(gravity, n);
    let along_length = length(along);
    if ((along_length < 0.05)) {
        return n;
    }
    return normalize(n + cross(n, along / along_length) * weather.runoff_tilt);
}


float3 weather_reflection_normal(float3 base_normal, WeatherSurfaceResponse weather) {
let n = normalize(base_normal);
    if ((!ENABLE_WEATHER_SURFACE)) {
        return n;
    }
    if ((weather.puddle <= 0.001)) {
        return weather_runoff_normal(n, weather);
    }
    let water_mask = smoothstep(0.05, 0.85, weather.puddle);
    return normalize(lerp(n, weather.water_normal, water_mask * 0.985));
}


float weather_coat_sky_share(float reflection_y) {
let window_end = max(weather_surface.film_fade.z, 0.02);
    let ceiling = clamp(weather_surface.film_fade.w, 0.0, 1.0);
    return ceiling * smoothstep(0.0, window_end, reflection_y);
}


WeatherCoatEnvironment weather_coat_environment(float3 reflection, float wetness, float puddle) {
WeatherCoatEnvironment result = (WeatherCoatEnvironment)0;
    let water = smoothstep(0.05, 0.80, puddle);
    let jka_reflection = normalize(float3(reflection.x, -reflection.z, reflection.y));
    let wet_lod = lerp(0.25, 0.12, pow(clamp(wetness, 0.0, 1.0), 1.25));
    let lod_fraction = lerp(wet_lod, 0.0, water);
    result.probe = textureSampleLevel(reflection_probe_texture, reflection_probe_sampler,
        jka_reflection, lod_fraction * float(max(textureNumLevels(reflection_probe_texture), 1u) - 1u)).rgb;
    result.sky = result.probe;
    result.sky_share = 0.0;
    if ((weather_surface.look.z > 0.5 && weather_surface.sun_radiance.w > 0.5)) {
        
        
        
        
        result.sky = sample_map_sky_renderer(reflection, lerp(0.30, 0.04, water));
        result.sky_share = weather_coat_sky_share(reflection.y);
    }
    result.radiance = lerp(result.probe, result.sky, result.sky_share);
    return result;
}


float weather_coat_strength(WeatherSurfaceResponse weather, float n_dot_v) {
var fresnel = 0.025 + 0.975 * pow(1.0 - n_dot_v, 5.0);
    if ((weather_surface.look.z > 0.5)) {
        
        fresnel = water_fresnel(n_dot_v, min(weather_wet_roughness(0.65, weather), 0.5));
    }
    
    
    
    
    let water_like = weather_water_like(weather);
    let coat_amount = max(
        pow(clamp(weather.wetness, 0.0, 1.0), 1.45),
        max(smoothstep(0.02, 0.75, weather.puddle), clamp(weather.runoff, 0.0, 1.0) * 0.9)
    );
    let film_response = 0.34 * weather_material_gloss_response() * weather_surface.look.w;
    let water_response = 0.92;
    return fresnel * coat_amount * lerp(film_response, water_response, water_like);
}


float3 weather_surface_coat(VertexOut input, WeatherSurfaceResponse weather) {
let wetness = weather.wetness;
    let puddle = weather.puddle;
    if (((lighting_settings.feature_flags.w & 255u) < 1u || (wetness <= 0.001 && puddle <= 0.001))) {
        return float3(0.0);
    }
    let n = weather_reflection_normal(input.world_normal, weather);
    let v = normalize(camera.camera_pos_time.xyz - input.world_position);
    let reflection = normalize(reflect(-v, n));
    let environment = weather_coat_environment(reflection, wetness, puddle);
    return environment.radiance * weather_coat_strength(weather, max(dot(n, v), 0.0));
}


float3 weather_surface_debug(VertexOut input, WeatherSurfaceResponse weather, uint mode) {
if ((mode == 8u)) {
        
        let shading = normalize(input.world_normal);
        let facet = weather_facet_normal(input.world_position, shading);
        let gravity = float3(0.0, -1.0, 0.0);
        let along = gravity - facet * dot(gravity, facet);
        let along_length = length(along);
        if ((along_length < 0.05)) {
            return float3(0.0, 0.0, 0.15);
        }
        let flow = along / along_length;
        return float3(
            
            djk_select(0.0, 1.0, flow.y > 0.001),
            
            clamp((1.0 - dot(facet, shading)) * 8.0, 0.0, 1.0),
            
            
            frac(dot(input.world_position, flow) / WEATHER_RUNOFF_ALONG)
        );
    }
    if ((mode == 6u)) {
        return float3(
            weather_material_porosity(),
            weather_material_gloss_response(),
            djk_select(0.0, 1.0, (material.header.z & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)
        );
    }
    if ((mode == 7u)) {
        let porosity = weather_material_porosity();
        let darkening = 0.34 * lerp(0.65, 1.0, porosity) * clamp(weather.runoff, 0.0, 1.0);
        return float3(clamp(darkening * 3.0, 0.0, 1.0));
    }
    if ((mode == 5u)) {
        return float3(
            clamp(weather.runoff, 0.0, 1.0),
            0.0,
            clamp(abs(weather.runoff_tilt) * 6.0, 0.0, 1.0)
        );
    }
    if ((mode == 1u)) {
        let film_only = clamp(weather.wetness - weather.puddle * 0.65, 0.0, 1.0);
        let dry = float3(0.05, 0.05, 0.05);
        let wet_film = float3(0.12, 0.48, 0.14);
        let standing_water = float3(0.05, 0.72, 1.0);
        return lerp(lerp(dry, wet_film, film_only), standing_water, weather.puddle);
    }
    if ((weather.wetness <= 0.001 && weather.puddle <= 0.001)) {
        return float3(0.02);
    }
    let n = weather_reflection_normal(input.world_normal, weather);
    let v = normalize(camera.camera_pos_time.xyz - input.world_position);
    let reflection = normalize(reflect(-v, n));
    let environment = weather_coat_environment(reflection, weather.wetness, weather.puddle);
    if ((mode == 2u)) {
        
        return float3(environment.sky_share, 1.0 - environment.sky_share, 0.0);
    }
    if ((mode == 3u)) {
        return environment.probe;
    }
    return environment.sky;
}


float weather_light_specular(float3 normal, float3 view_direction, float3 light_direction, WeatherSurfaceResponse weather) {
let wet = clamp(weather.wetness, 0.0, 1.0);
    
    
    let water_like = weather_water_like(weather);
    let amount = max(pow(wet, 1.35), water_like * 0.92)
        * lerp(weather_material_gloss_response(), 1.0, water_like);
    if ((weather_surface.look.z > 0.5)) {
        
        
        return amount * 0.3 * water_specular(normal, view_direction, light_direction,
            lerp(0.42, 0.18, water_like));
    }
    let half_vector = normalize(light_direction + view_direction);
    return amount
        * pow(max(dot(normal, half_vector), 0.0), lerp(30.0, 140.0, max(wet, water_like)))
        * lerp(0.18, 0.48, water_like);
}


float3 weather_sun_glint(VertexOut input, WeatherSurfaceResponse weather) {
if ((weather_surface.look.z < 0.5 || weather.wetness <= 0.001)) {
        return float3(0.0);
    }
    let sun = weather_surface.sun_radiance.rgb * weather_surface.sun_direction.w;
    if ((max(sun.r, max(sun.g, sun.b)) <= 0.001)) {
        return float3(0.0);
    }
    let n = weather_reflection_normal(input.world_normal, weather);
    let v = normalize(camera.camera_pos_time.xyz - input.world_position);
    let l = normalize(-weather_surface.sun_direction.xyz);
    
    
    
    let water_like = weather_water_like(weather);
    let amount = max(pow(clamp(weather.wetness, 0.0, 1.0), 1.35), water_like)
        * weather_material_gloss_response();
    let glint = sun * (water_specular(n, v, l, lerp(0.42, 0.16, water_like)) * amount * 0.5);
    
    
    if ((max(glint.r, max(glint.g, glint.b)) < 0.002)) {
        return float3(0.0);
    }
    var visibility = 1.0;
    if ((ENABLE_CASCADED_SHADOWS && shadow_settings.light_direction_enabled.w > 0.5)) {
        visibility = cascaded_shadow_visibility(input, n);
    }
    return glint * visibility;
}


float2 ocean_sky_uv(float s, float t) {
return clamp(float2((s + 1.0) * 0.5, (1.0 - t) * 0.5), float2(0.001), float2(0.999));
}


float3 sample_map_sky_renderer(float3 direction, float roughness) {
let d = normalize(float3(direction.x, -direction.z, direction.y));
    let a = abs(d);
    
    
    let levels = max(textureNumLevels(sky_rt), 1u);
    let lod = clamp(roughness, 0.0, 1.0) * float(levels - 1u);
    if ((a.x >= a.y && a.x >= a.z)) {
        if ((d.x >= 0.0)) {
            let m = a.x;
            return textureSampleLevel(sky_rt, sky_sampler, ocean_sky_uv(-d.y / m, d.z / m), lod).rgb;
        }
        let m = a.x;
        return textureSampleLevel(sky_lf, sky_sampler, ocean_sky_uv(d.y / m, d.z / m), lod).rgb;
    }
    if ((a.y >= a.x && a.y >= a.z)) {
        if ((d.y >= 0.0)) {
            let m = a.y;
            return textureSampleLevel(sky_bk, sky_sampler, ocean_sky_uv(d.x / m, d.z / m), lod).rgb;
        }
        let m = a.y;
        return textureSampleLevel(sky_ft, sky_sampler, ocean_sky_uv(-d.x / m, d.z / m), lod).rgb;
    }
    if ((d.z >= 0.0)) {
        let m = a.z;
        return textureSampleLevel(sky_up, sky_sampler, ocean_sky_uv(-d.y / m, -d.x / m), lod).rgb;
    }
    let m = a.z;
    return textureSampleLevel(sky_dn, sky_sampler, ocean_sky_uv(-d.y / m, d.x / m), lod).rgb;
}


float3 foliage_noise_position(float3 position, float4 wind, float variation) {
let speed = length(wind.xy);
    if ((speed <= 0.00001)) { return position; }
    let direction = wind.xy / speed;
    let root_m = position.xz / 64.0;
    let advected = root_m - wind.zw;
    
    
    let broad = textureSampleLevel(foliage_wind_noise, foliage_wind_sampler,
        advected * 0.025, 0.0).r * 2.0 - 1.0;
    let detail_uv = advected * 0.075
        + float2(variation * 19.17, variation * 7.31)
        + position.y * float2(0.00017, 0.00011);
    let detail = textureSampleLevel(foliage_wind_noise, foliage_wind_sampler,
        detail_uv, 0.0).r * 2.0 - 1.0;
    
    
    
    let response = min(speed * 0.85, 1.4);
    let along = (0.5 + 1.8 * broad + 1.9 * detail) * response;
    let across = 0.75 * detail * response;
    let horizontal = direction * along + float2(-direction.y, direction.x) * across;
    return position + float3(horizontal.x, 0.25 * detail * response, horizontal.y);
}


float3 foliage_wind_position(float3 position, uint material_word, float4 wind) {
if (((material_word & MATERIAL_FLAG_FOLIAGE_WIND) == 0u)) { return position; }
    return foliage_noise_position(position, wind, 0.0);
}


uint surface_material_id(uint material_word) {
return (material_word & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT;
}


bool is_authored_snow(uint material_word) {
return surface_material_id(material_word) == MATERIAL_SNOW_WORD;
}


bool ninja_snow_composite_mode() {
return surface_deformation.header.y == FOOTPRINT_MODE_NINJA_COMPOSITE;
}


float ninja_snow_weight(float3 position) {
let radius = surface_deformation.snowflow_params2.z;
    let distance_to_focus = distance(position.xz, surface_deformation.legacy_bounds.xy);
    return 1.0 - smoothstep(radius * 0.8, radius, distance_to_focus);
}


float3 ninja_snow_vertex_offset(float3 position, float3 normal) {
return float3(0.0);
}


NinjaSnowShading ninja_snow_material(float3 position, float3 normal, float3 eye, float3 direction) {
return djk_make_NinjaSnowShading(float3(1.0), normal, 1.0);
}


bool ninja_snow_receiver_active(uint shell_kind, uint material_word, uint tc_gen, uint flags) {
if ((!is_authored_snow(material_word) || tc_gen == 1u)) { return false; }
    if ((ninja_snow_composite_mode())) {
        return shell_kind == 0u && surface_deformation.snowflow_header.z != 0u && ((flags & MATERIAL_FLAG_OPAQUE_STAGE) != 0u || (material_word & MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE) != 0u) && (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) == 0u;
    }
    return shell_kind == 1u && surface_deformation.header.y == FOOTPRINT_MODE_NINJA
        && surface_deformation.snowflow_header.y != 0u;
}


float4 ninja_snow_apply_albedo(float4 base, NinjaSnowShading snow) {
return float4(base.rgb * snow.color_scale, base.a);
}


bool xz_inside_bounds(float2 position, float4 bounds) {
return position.x >= bounds.x && position.y >= bounds.y && position.x <= bounds.z && position.y <= bounds.w;
}


float3x3 footprint_basis(LegacyStampGpu stamp) {
let n = normalize(stamp.normal_depth.xyz);
    var forward = stamp.forward_half_length.xyz - n * dot(stamp.forward_half_length.xyz, n);
    if ((dot(forward, forward) < 1e-5)) {
        let helper = djk_select(float3(1.0,0.0,0.0), float3(0.0,0.0,1.0), abs(n.x) > 0.8);
        forward = cross(n, helper);
    }
    forward = normalize(forward);
    return float3x3(normalize(cross(n, forward)), forward, n);
}


float4 sample_stock_footprint(uint kind, float2 uv) {
if ((kind == 0u)) { return textureSampleLevel(stock_footstep_l, stock_footstep_sampler, uv, 0.0); }
    return textureSampleLevel(stock_footstep_r, stock_footstep_sampler, uv, 0.0);
}


float4 shade_stock_2d_footprints(float3 world_position, float4 color) {
if ((surface_deformation.header.x == 0u || !xz_inside_bounds(world_position.xz, surface_deformation.legacy_bounds))) {
        return color;
    }
    var out_color = color;
    let count = min(surface_deformation.header.x, MAX_SURFACE_DEFORMATION_STAMPS);
    let available = surface_deformation.header.z;
    for (var i = 0u; i < count; i = i + 1u) {
        let stamp = surface_deformation.stamps[i];
        let coarse = world_position.xz - stamp.position_half_width.xz;
        if ((abs(coarse.x) > 8.5 || abs(coarse.y) > 12.5 || abs(world_position.y - stamp.position_half_width.y) > 5.0)) { continue; }
        let kind = min(stamp.foot_kind.x, 1u);
        if (((available & (1u << kind)) == 0u)) { continue; }
        let basis = footprint_basis(stamp);
        let delta = world_position - stamp.position_half_width.xyz;
        if ((abs(dot(delta, basis[2])) > 3.0)) { continue; }
        let local = float2(dot(delta,basis[0]), dot(delta,basis[1])) / JKA_MARK_RADIUS;
        if ((abs(local.x) > 1.0 || abs(local.y) > 1.0)) { continue; }
        let mark = sample_stock_footprint(kind, float2(0.5 + local.x*0.5, 0.5 - local.y*0.5));
        let blend_mode = (surface_deformation.header.w >> (kind * 4u)) & 0x0fu;
        if ((blend_mode == 1u)) { out_color = float4(out_color.rgb * mark.rgb, out_color.a); }
        else if ((blend_mode == 2u)) { out_color = float4(out_color.rgb * (float3(1.0)-mark.rgb), out_color.a); }
        else if ((blend_mode == 3u)) { out_color = float4(out_color.rgb + mark.rgb, out_color.a); }
        else { out_color = float4(lerp(out_color.rgb, mark.rgb, clamp(mark.a,0.0,1.0)), out_color.a); }
    }
    return out_color;
}


float2 snowflow_uv(float2 world_xz) {
return frac(world_xz / surface_deformation.snowflow_params.z);
}


float snowflow_falloff(float2 world_xz) {
if ((surface_deformation.snowflow_header.y == 0u)) { return 0.0; }
    let centre = surface_deformation.snowflow_params.xy;
    let size = surface_deformation.snowflow_params.z;
    let d = abs(world_xz - centre) / (size * 0.5);
    return 1.0 - smoothstep(0.80, 0.96, max(d.x, d.y));
}


float4 snowflow_sample_uv(float2 uv) {
if ((surface_deformation.snowflow_header.x == 0u)) {
        return textureSampleLevel(snowflow_field_0, snowflow_field_sampler, uv, 0.0);
    }
    return textureSampleLevel(snowflow_field_1, snowflow_field_sampler, uv, 0.0);
}


float4 snowflow_sample(float2 world_xz) {
return snowflow_sample_uv(snowflow_uv(world_xz));
}


float snowflow_hash21(float2 p) {
var p3 = frac(float3(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return frac((p3.x + p3.y) * p3.z);
}


float2 snowflow_grad2(float2 i) {
let a = snowflow_hash21(i) * 6.28318530718;
    return float2(cos(a), sin(a));
}


float snowflow_noise2(float2 p) {
let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let ga = snowflow_grad2(i + float2(0.0, 0.0));
    let gb = snowflow_grad2(i + float2(1.0, 0.0));
    let gc = snowflow_grad2(i + float2(0.0, 1.0));
    let gd = snowflow_grad2(i + float2(1.0, 1.0));
    let va = dot(ga, f - float2(0.0, 0.0));
    let vb = dot(gb, f - float2(1.0, 0.0));
    let vc = dot(gc, f - float2(0.0, 1.0));
    let vd = dot(gd, f - float2(1.0, 1.0));
    return va + (vb - va) * u.x + (vc - va) * u.y
        + (va - vb - vc + vd) * u.x * u.y;
}


float snowflow_filtered_height(float2 world_xz) {
let w = snowflow_falloff(world_xz);
    if ((w <= 0.0)) { return 0.0; }
    let size = surface_deformation.snowflow_params.z;
    let spacing = surface_deformation.snowflow_params2.y;
    let base = snowflow_uv(world_xz);
    let r = spacing / size;
    var acc = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let wt = float((2 - abs(i)) * (2 - abs(j))) * (1.0 / 16.0);
            let s = snowflow_sample_uv(base + float2(float(i), float(j)) * r);
            acc += (s.g - s.r) * wt;
        }
    }
    return acc * w;
}


float3 snowflow_deformed_normal(float3 world_position, float3 base_normal) {
let w = snowflow_falloff(world_position.xz);
    if ((w <= 0.0)) { return normalize(base_normal); }
    let step = surface_deformation.snowflow_params.w * 2.0;
    let a = snowflow_sample(world_position.xz + float2(step,0.0));
    let b = snowflow_sample(world_position.xz - float2(step,0.0));
    let c = snowflow_sample(world_position.xz + float2(0.0,step));
    let d = snowflow_sample(world_position.xz - float2(0.0,step));
    let gx = ((a.g-a.r) - (b.g-b.r)) / (2.0*step) * w;
    let gz = ((c.g-c.r) - (d.g-d.r)) / (2.0*step) * w;
    
    
    return normalize(base_normal + float3(-gx, 0.0, -gz));
}


float4 deform_surface_deformation_vertex(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell) {
if ((ninja_snow_composite_mode())) {
        return float4(position, 0.0);
    }
    if ((!allow_shell || instance_index == 0u ||
        !is_authored_snow(material_word) || normalize(normal).y <= 0.35)) {
        return float4(position, 0.0);
    }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_NINJA && surface_deformation.snowflow_header.y != 0u)) {
        let n = normalize(normal);
        return float4(position + ninja_snow_vertex_offset(position, n) * ninja_snow_weight(position) + n * 0.025, 1.0);
    }
    if ((surface_deformation.header.y != FOOTPRINT_MODE_3D)) { return float4(position, 0.0); }
    let height = max(snowflow_filtered_height(position.xz), 0.0);
    return float4(position + normalize(normal) * (height + 0.025), 1.0);
}


float3 surface_deformation_vertex_normal(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell) {
if ((!allow_shell || instance_index == 0u || surface_deformation.header.y != FOOTPRINT_MODE_3D ||
        !is_authored_snow(material_word) || normalize(normal).y <= 0.35)) {
        return normalize(normal);
    }
    return snowflow_deformed_normal(position, normal);
}


bool surface_deformation_should_discard(float3 world_position, uint material_word, float3 world_normal, uint shell_kind, float shell_coverage, float2 pixel_position, bool allow_shell) {
if ((shell_kind == 0u)) { return false; }
    if ((ninja_snow_composite_mode())) { return true; }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_NINJA)) {
        return !allow_shell || surface_deformation.snowflow_header.y == 0u ||
            !is_authored_snow(material_word) || normalize(world_normal).y <= 0.25 ||
            ninja_snow_weight(world_position) <= 0.0;
    }
    if ((!allow_shell || surface_deformation.header.y != FOOTPRINT_MODE_3D ||
        !is_authored_snow(material_word) || normalize(world_normal).y <= 0.25 ||
        snowflow_falloff(world_position.xz) <= 0.0)) { return true; }
    
    
    
    
    
    return false;
}


float4 shade_snowflow_state(float3 world_position, float4 color) {
let weight = snowflow_falloff(world_position.xz);
    if ((weight <= 0.001)) { return color; }

    
    
    
    let d_uv = snowflow_uv(world_position.xz);
    let center = snowflow_sample_uv(d_uv);
    if ((max(max(center.r, center.g), center.b) < 0.00001)) { return color; }
    let ddx_w = ddx(world_position);
    let ddy_w = ddy(world_position);
    let footprint_min = max(min(length(ddx_w.xz), length(ddy_w.xz)), 1e-4);
    let deform_texel = surface_deformation.snowflow_params.w;
    let step = max(deform_texel * 2.0, footprint_min * 1.4);
    let e_uv = step / surface_deformation.snowflow_params.z;
    let dx_a = snowflow_sample_uv(d_uv + float2(e_uv, 0.0));
    let dx_b = snowflow_sample_uv(d_uv - float2(e_uv, 0.0));
    let dz_a = snowflow_sample_uv(d_uv + float2(0.0, e_uv));
    let dz_b = snowflow_sample_uv(d_uv - float2(0.0, e_uv));
    let wide = clamp(footprint_min / (deform_texel * 4.0), 0.0, 1.0) * 0.8;
    let state = lerp(center, (center + dx_a + dx_b + dz_a + dz_b) * 0.2, wide);

    let metres_per_unit = surface_deformation.snowflow_params2.x;
    let deform_depth = state.r * metres_per_unit * weight;
    let deform_berm = state.g * metres_per_unit * weight;
    let compression = clamp(state.b, 0.0, 1.0) * weight;

    
    
    var rgb = color.rgb;
    
    
    
    let trough_dark = clamp(deform_depth * 1.15 + compression * 0.20, 0.0, 1.0);
    rgb *= lerp(float3(1.0), float3(0.84, 0.87, 0.92), trough_dark * 0.40);
    if ((deform_berm > 0.002)) {
        let loose = clamp(deform_berm * 5.0, 0.0, 1.0);
        rgb *= lerp(float3(1.0), float3(1.047, 1.040, 1.021), loose * 0.55);
        
        
        
        
        
        let slope_x = ((dx_a.g - dx_a.r) - (dx_b.g - dx_b.r)) / max(2.0 * step, 1e-4);
        let slope_z = ((dz_a.g - dz_a.r) - (dz_b.g - dz_b.r)) / max(2.0 * step, 1e-4);
        let berm_slope = smoothstep(0.06, 0.62, length(float2(slope_x, slope_z))) * weight;
        rgb *= lerp(float3(1.0), float3(0.72, 0.77, 0.86), berm_slope * 0.68);

        
        let inner_berm = clamp(loose * (deform_depth * 2.2 + compression * 0.9), 0.0, 1.0);
        rgb *= lerp(float3(1.0), float3(0.86, 0.89, 0.94), inner_berm * 0.34);
        let world_m = world_position.xz * metres_per_unit;
        let chunk = snowflow_noise2(world_m * 34.0) * 0.5 + 0.5;
        rgb *= 1.0 - loose * 0.10 * chunk;
    }
    
    rgb *= lerp(float3(1.0), float3(0.725, 0.751, 0.799), compression * 0.85);
    let ao = 1.0 - clamp(deform_depth * 1.9, 0.0, 1.0) * 0.38;
    let cave_tint = lerp(float3(1.0), float3(0.55,0.72,1.0), (1.0-ao)*0.95);
    rgb *= ao * cave_tint;
    return float4(rgb, color.a);
}


float4 shade_surface_deformation(float3 world_position, float3 world_normal, uint material_word, uint tc_gen, uint shell_kind, float shell_darkness, float4 color) {
if ((tc_gen == 1u)) { return color; }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_2D)) {
        if ((!is_authored_snow(material_word))) { return color; }
        return shade_stock_2d_footprints(world_position, color);
    }
    if ((surface_deformation.header.y == FOOTPRINT_MODE_3D && is_authored_snow(material_word))) {
        
        
        
        
        return shade_stock_2d_footprints(world_position, shade_snowflow_state(world_position, color));
    }
    return color;
}


float2 vanilla_wake_slope(float3 position, uint flags_w, uint flags_z, uint tcgen) {
if ((flags_w & MATERIAL_FLAG_VANILLA_WATER_WAKE) == 0u ||
       (flags_z & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u || tcgen == 1u ||
       vanilla_wake_planes.info.w <= 0.0) { return float2(0.0); }
    let uv = (position.xz - vanilla_wake_planes.info.xy) * vanilla_wake_planes.info.z;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) { return float2(0.0); }
    let edge = min(min(uv.x, 1.0-uv.x), min(uv.y, 1.0-uv.y));
    for (var layer = 0u; layer < uint(vanilla_wake_planes.info.w); layer++) {
        if (abs(position.y - vanilla_wake_planes.planes[layer].x) <= 2.0) {
            return textureSampleLevel(vanilla_wake_atlas, base_sampler, uv, int(layer), 0.0).rg * smoothstep(0.0, 0.08, edge);
        }
    }
    return float2(0.0);
}


float2 vanilla_wake_uv(float2 uv, float2 slope) {
return uv + slope * 0.12;
}


float3 vanilla_wake_normal(float3 normal, float2 slope) {
if (all(slope == float2(0.0))) { return normal; }
    return normalize(normal + float3(slope.x, 0.0, slope.y) * sign(normal.y));
}


bool static_sun_lightmap_receiver(VertexOut input) {
return (lighting_settings.baked_sun_debug_mode.z & 1u) != 0u
        && (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && input.shell_kind == 0u
        && ((material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u || material_tc_gen() == 1u);
}


float sample_dynamic_cascade(float3 world_position, float3 normal, int cascade) {
if (textureNumLayers(shadow_texture) < 9u) { return 1.0; }
    let coverage = shadow_settings.dynamic_coverage[uint(cascade)];
    let empty_region = asfloat(coverage);
    if (any(empty_region.xy > empty_region.zw)) { return 1.0; }
    let texel = shadow_settings.cascade_texel_sizes[uint(cascade)];
    let offset = normal * (shadow_settings.bevy_params.y * texel)
        - normalize(shadow_settings.light_direction_enabled.xyz) * shadow_settings.bevy_params.x;
    let clip = mul(float4(world_position + offset, 1.0), shadow_settings.view_proj[uint(cascade)]);
    let ndc = clip.xyz / clip.w;
    let region = asfloat(coverage);
    if (any(ndc.xy < region.xy) || any(ndc.xy > region.zw)) { return 1.0; }
    if (ndc.z < 0.0 || ndc.z > 1.0) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5,-0.5) + float2(0.5);
    return sample_shadow_map_bevy_castano(uv, ndc.z, cascade + 5);
}


float lightmap_moving_sun_visibility(VertexOut input) {
    if (!ENABLE_CASCADED_SHADOWS || shadow_settings.light_direction_enabled.w < 1.5 || shadow_settings.params.w < 0.5) { return 1.0; }
let depth = max(dot(input.world_position-camera.camera_pos_time.xyz,
        normalize(shadow_settings.camera_forward.xyz)),0.0);
    var cascade = 0;
    if (depth > shadow_settings.split_depths.x) { cascade = 1; }
    if (depth > shadow_settings.split_depths.y) { cascade = 2; }
    if (depth > shadow_settings.split_depths.z) { cascade = 3; }
    if (depth > shadow_settings.split_depths[uint(cascade)]) { return 1.0; }
    var visibility = sample_dynamic_cascade(input.world_position,input.world_normal,cascade);
    if (cascade < 3) {
        let far = shadow_settings.split_depths[uint(cascade)];
        let near = (1.0-shadow_settings.bevy_params.z)*far;
        if (depth >= near) {
            let next = sample_dynamic_cascade(input.world_position,input.world_normal,cascade+1);
            visibility = lerp(visibility,next,(depth-near)/(far-near));
        }
    }
    return visibility;
}


// Independent paged, hardware-filtered celestial shadow corrections.
uint adaptive_sun_word(uint offset,uint width) {
    uint4 bytes=uint4(round(static_sun_detail.Load(int3(int(offset%width),int(offset/width),0))*255.0));
    return bytes.x | (bytes.y<<8u) | (bytes.z<<16u) | (bytes.w<<24u);
}
// Hardware-filtered virtual tiles; all interpolation knots resolved at bake.
float2 adaptive_sun_lookup_impl(float2 uv,bool diagnostic) {
    uint width,height,levels;
    static_sun_detail.GetDimensions(0u,width,height,levels);
    if (width!=4096u || height<2u) return float2(0.0);
    uint lw,lh,ll;
    lightmap_texture.GetDimensions(0u,lw,lh,ll);
    uint2 dims=uint2(lw,lh);
    float2 at=clamp(uv*float2(dims*8u)-0.5,float2(0.0),float2(dims*8u-1u));
    uint2 cell=uint2(at)/8u;
    uint entry=adaptive_sun_word(4u+cell.y*dims.x+cell.x,width);
    if (entry==0u) return float2(0.0);
    float2 local=at-float2(cell*8u);
    if (diagnostic) {
        uint mask=(entry>>26u)&15u;
        float2 f=clamp(local-7.0,float2(0.0),float2(1.0));
        float a=float(mask&1u),b=float((mask>>1u)&1u),c=float((mask>>2u)&1u),d=float((mask>>3u)&1u);
        return float2(0.0,lerp(lerp(a,b,f.x),lerp(c,d,f.x),f.y));
    }
    float2 origin=float2(float(entry&4095u),float((entry>>12u)&4095u));
    float2 tile_uv=(origin+float2(1.5)+local*(float(1u<<(entry>>30u))*0.5))/float2(width,height);
    float4 channels=static_sun_detail.SampleLevel(lightmap_sampler,tile_uv,0.0);
    float delta=(channels[(entry>>24u)&3u]*255.0-128.0)/127.0;
    return float2(delta,0.0);
}
float2 adaptive_sun_lookup(float2 uv) {return adaptive_sun_lookup_impl(uv,true);}
float adaptive_sun_delta(float2 uv) {return adaptive_sun_lookup_impl(uv,false).x;}

float3 adaptive_local_delta(float2 uv) {
    uint width,height,levels;
    static_sun_detail.GetDimensions(0u,width,height,levels);
    if (width!=4096u || height<2u) return float3(0.0);
    uint base=adaptive_sun_word(3u,width);
    if (base==0u) return float3(0.0);
    uint lw,lh,ll;
    lightmap_texture.GetDimensions(0u,lw,lh,ll);
    uint2 dims=uint2(lw,lh);
    float2 at=clamp(uv*float2(dims*8u)-0.5,float2(0.0),float2(dims*8u-1u));
    uint2 cell=uint2(at)/8u;
    uint entry=adaptive_sun_word(base+8u+cell.y*dims.x+cell.x,width);
    if (entry==0u) return float3(0.0);
    float2 local=at-float2(cell*8u);
    float2 origin=float2(float(entry&4095u),float(((entry>>12u)&4095u)+base/width));
    float2 tile_uv=(origin+float2(1.5)+local*(float(1u<<(entry>>30u))*0.5))/float2(width,height);
    float3 scale=float3(asfloat(adaptive_sun_word(base+4u,width)),asfloat(adaptive_sun_word(base+5u,width)),asfloat(adaptive_sun_word(base+6u,width)));
    return (static_sun_detail.SampleLevel(lightmap_sampler,tile_uv,0.0).rgb*255.0-128.0)/127.0*scale;
}

float4 refine_composed_sun(float3 lightmap,float flux,VertexOut input) {
    if ((lighting_settings.baked_sun_debug_mode.w & (1u<<10u))==0u || lighting_settings.runtime_sun_radiance.w<0.5) return float4(lightmap,flux);
    float delta=adaptive_sun_delta(input.lightmap_uv);
    if (delta==0.0) return float4(lightmap,flux);
    float3 gain=float3(1.0);
    if ((lighting_settings.baked_sun_debug_mode.w & (1u<<8u))!=0u) gain=baked_sky_overlay_gain(input.lightmap_uv);
    float gain_y=max(baked_luminance(gain),1e-4);
    float corrected=max(flux+delta*gain_y,0.0);
    float applied=(corrected-flux)/gain_y;
    return float4(max(lightmap+lighting_settings.runtime_sun_radiance.rgb*gain*applied,float3(0.0)),corrected);
}

float4 static_csm_composed_sun(float3 lightmap, float flux, VertexOut input, float4 refined) {
if ((lighting_settings.baked_sun_debug_mode.z & 8u) == 0u || lighting_settings.runtime_sun_radiance.w < 0.5) {
        return float4(0.0);
    }
    let depth = max(dot(input.world_position - camera.camera_pos_time.xyz,
        normalize(shadow_settings.camera_forward.xyz)), 0.0);
    let far = shadow_settings.split_depths[uint(clamp(int(shadow_settings.bevy_params.w + 0.5), 1, 4) - 1)];
    let inside = 1.0 - smoothstep(far * 0.85, far, depth);
    if (inside <= 0.0) { return float4(0.0); }
    let aux = textureSampleLevel(static_sun_aux, lightmap_sampler, input.lightmap_uv, 0.0);
    if (aux.g > 0.5) { return float4(0.0); }
    let unshadowed = flux + aux.r * 4.0;
    let radiance = lighting_settings.runtime_sun_radiance.rgb;
    let csm = max(lightmap + radiance * (unshadowed * sun_shadow_transmission(input, input.world_normal) - flux), float3(0.0));
    if (inside >= 1.0) { return float4(csm, 1.0); }
    var baked = refined.rgb;
    if (refined.a > 0.0) {
        baked = max(refined.rgb - radiance * refined.a * (1.0 - lightmap_moving_sun_visibility(input)) * shadow_settings.params.z, float3(0.0));
    }
    return float4(lerp(baked, csm, inside), 1.0);
}


float3 shade_composed_sun(float3 lightmap, float flux, VertexOut input) {
    if ((lighting_settings.baked_sun_debug_mode.w & (1u<<11u))!=0u) {
        float support=adaptive_sun_lookup(input.lightmap_uv).y;
        return lerp(float3(0.13,0.02,0.02),float3(0.05,1.0,0.15),support);
    }
let refined=refine_composed_sun(lightmap,flux,input);
    let static_csm = static_csm_composed_sun(lightmap, flux, input,refined);
    if (static_csm.w > 0.5) { return static_csm.rgb; }
    if (refined.a <= 0.0) { return refined.rgb; }
    let visibility = lightmap_moving_sun_visibility(input);
    if (lighting_settings.runtime_sun_radiance.w > 0.5) {
        return max(refined.rgb-lighting_settings.runtime_sun_radiance.rgb*refined.a*(1.0-visibility)*shadow_settings.params.z,float3(0.0));
    }
    if (visibility >= 0.9999) { return lightmap; }
    
    
    let moving_fraction = clamp(flux, 0.0, 1.0);
    return lightmap-max(lightmap-baked_local_total(input),float3(0.0))*moving_fraction*(1.0-visibility);
}


bool lamp_raster_receiver_culling_safe() {
return true;
}


float sample_baked_local(float2 uv, int layer) {
let dims = int2(textureDimensions(baked_local_texture));
    let at = uv * float2(dims) - 0.5;
    let p = int2(floor(at)); let f = frac(at);
    let a = textureLoad(baked_local_texture, clamp(p,int2(0),dims-1),layer,0).r;
    let b = textureLoad(baked_local_texture, clamp(p+int2(1, 0),int2(0),dims-1),layer,0).r;
    let c = textureLoad(baked_local_texture, clamp(p+int2(0, 1),int2(0),dims-1),layer,0).r;
    let d = textureLoad(baked_local_texture, clamp(p+int2(1, 1),int2(0),dims-1),layer,0).r;
    return max(lerp(lerp(a,b,f.x),lerp(c,d,f.x),f.y),0.0);
}


bool composed_lightmap_receiver(VertexOut input) {
return (lighting_settings.baked_sun_debug_mode.z & 3u) != 0u && lightmapped_shadow_receiver(input);
}


bool lightmapped_shadow_receiver(VertexOut input) {
return (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && input.shell_kind == 0u
        && ((material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u || material_tc_gen() == 1u);
}


bool baked_local_receiver(VertexOut input) {
return (lighting_settings.baked_sun_debug_mode.z & 2u) != 0u && composed_lightmap_receiver(input);
}


bool local_light_already_baked(PointLight light, VertexOut input) {
let cached_vertex_lamps = (lighting_settings.baked_sun_debug_mode.w & (1u << 14u)) != 0u && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE) && (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) == 0u && (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && input.shell_kind == 0u;
    return light.shape.w > 0.5 && (baked_local_receiver(input) || cached_vertex_lamps) && !dynamic_light_debug_enabled();
}


float inferred_lamp_weight(PointLight light, float3 position, float3 normal) {
let delta=light.position_radius.xyz-position;
    let d2=dot(delta,delta); let radius=max(light.position_radius.w,1.0);
    if (d2>=radius*radius || d2<0.0001) {return 0.0;}
    let toward=delta*rsqrt(d2);
    let receive=max(dot(normalize(normal),toward),0.0);
    var emission=1.0;
    if (light.emitter.w>=0.5 && light.emitter.w<2.5) {
        let cosine=dot(normalize(light.emitter.xyz),-toward);
        emission=djk_select(max(cosine,0.0),abs(cosine),light.emitter.w>1.5);
    }
    let window=max(1.0-d2/(radius*radius),0.0);
    return max(light.shape.y,0.0)*receive*emission*window*window/(d2+256.0);
}


float inferred_lamp_block(PointLight light, VertexOut input) {
if (lamp_raster_receiver_culling_safe() && !baked_local_moving_maybe(light,input.world_position)) {return 0.0;}
    let weight=inferred_lamp_weight(light,input.world_position,input.world_normal);
    if (weight<=0.0 || light.shadow.x<0.5) {return 0.0;}
    let moving=baked_local_moving_visibility(light,input.world_position,input.world_normal);
    if (moving>=0.9999) {return 0.0;}
    
    let stationary=sample_local_shadow_visibility(light,input.world_position,input.world_normal);
    return weight*stationary*(1.0-moving);
}


float3 remove_inferred_blocked(float3 color, float blocked) {
if (blocked<=0.0) {return color;}
    let baseline=max(dot(max(color,float3(0.0)),float3(0.2126,0.7152,0.0722)),1e-6);
    let fraction=min(0.52,0.65*blocked/baseline);
    return color*(1.0-fraction);
}


float3 shade_original_lamp_shadows(float3 lightmap, VertexOut input) {
let vertex_lit = input.shell_kind == 0u && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX);
    if (!lightmapped_shadow_receiver(input) && !vertex_lit) {return lightmap;}
    let ids=uint2(lighting_settings.baked_indirect_curve.zw);
    
    
    
    
    
    
    if ((lighting_settings.baked_sun_debug_mode.w & 4u) != 0u && lamp_raster_receiver_culling_safe()) {
        var shadow_possible = false;
        for (var j=0u; j<4u; j+=1u) {
            let encoded=(ids[j/2u]>>((j%2u)*8u))&255u;
            if (encoded == 0u) { continue; }
            let lamp=dynamic_lights[encoded-1u];
            
            let delta=input.world_position-lamp.position_radius.xyz;
            if (dot(delta,delta) > lamp.position_radius.w*lamp.position_radius.w) {continue;}
            if (baked_local_moving_maybe(lamp,input.world_position)) { shadow_possible = true; break; }
        }
        if (!shadow_possible) {return lightmap;}
    }
    var blocked=0.0;
    for (var i=0u;i<4u;i+=1u) {
        let encoded=(ids[i/2u]>>((i%2u)*8u))&255u;
        if (encoded==0u) {continue;}
        blocked+=inferred_lamp_block(dynamic_lights[encoded-1u],input);
    }
    return remove_inferred_blocked(lightmap,blocked);
}


float3 shade_baked_local(float3 lightmap, VertexOut input) {
if ((lighting_settings.baked_sun_debug_mode.z & 4u) != 0u) {
        if ((lighting_settings.baked_sun_debug_mode.w & 1u)==0u) {return lightmap;}
        return shade_original_lamp_shadows(lightmap,input);
    }
    if (!baked_local_receiver(input) || (lighting_settings.baked_sun_debug_mode.w & 1u) == 0u) { return lightmap; }
    var blocked = float3(0.0);
    var inferred = 0.0;
    let ids=uint2(lighting_settings.baked_indirect_curve.zw);
    for (var i=0u;i<4u;i+=1u) {
        let encoded=(ids[i/2u] >> ((i%2u)*8u)) & 255u;
        if (encoded==0u) {continue;}
        let light=dynamic_lights[encoded-1u];
        if (light.shadow.x < 0.5) { continue; }
        
        
        
        
        
        if (light.shape.w < -0.5) { inferred += inferred_lamp_block(light,input); continue; }
        if (light.shape.w < 0.5) { continue; }
        let delta = light.position_radius.xyz - input.world_position;
        if (dot(delta,delta) >= light.position_radius.w*light.position_radius.w) { continue; }
        let visibility = baked_local_moving_visibility(light,input.world_position,input.world_normal);
        if (visibility >= 0.9999) { continue; }
        blocked += light.color_intensity.rgb * sample_baked_local(input.lightmap_uv,int(light.shape.w-1.0)) * (1.0-visibility);
    }
    return remove_inferred_blocked(max(lightmap-blocked,float3(0.0)),inferred);
}


float3 baked_local_total(VertexOut input) {
if (!baked_local_receiver(input)) { return float3(0.0); }
    
    let first = int(textureNumLayers(baked_local_texture)) - 3;
    if (first < 0) { return float3(0.0); }
    return float3(sample_baked_local(input.lightmap_uv,first),
        sample_baked_local(input.lightmap_uv,first+1),
        sample_baked_local(input.lightmap_uv,first+2));
}


bool shadow_coverage_contains(uint4 mask, float2 ndc) {
let tile = uint2(clamp(floor((ndc * 0.5 + float2(0.5)) * float2(16.0, 8.0)), float2(0.0), float2(15.0, 7.0)));
    let bit = tile.y * 16u + tile.x;
    return (mask[bit >> 5u] & (1u << (bit & 31u))) != 0u;
}
