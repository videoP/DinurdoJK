// WP01 full source candidate; encoded_public.wgsl
// WGSL column vectors represented as Slang rows. Compile with -matrix-layout-row-major.
// Only requested BSP entry points emitted; shared helpers retain original code.
#include "full_compat.slang"
#include "djk_shared/interface__Camera_b89b434d6011.slang"
#include "djk_shared/materials__Material_620f86f64d48.slang"

struct PlanarReflectionSettings {
    float4 planes[4];
    float4 viewport;
    float4 debug;
};
#include "djk_shared/lighting__PointLight_1a824a60202a.slang"

struct ClusterRecord {
    uint count;
    uint indices[64];
};
#include "djk_shared/lighting__LightingSettings_5d3d81149e3e.slang"

struct PbrSettings {
    uint4 values;
    float4 deluxe;
};

struct StaticLightGridSettings {
    float4 origin_enabled;
    float4 inv_size;
    float4 bounds;
};
#include "djk_shared/lighting__IrradianceVolumeSettings_655a103f9a8e.slang"
#include "djk_shared/lighting__StaticPbrLighting_5ba0f3fca417.slang"

struct SurfaceFogSettings {
    float4 color_depth;
    float4 flags;
};
#include "djk_shared/atmosphere__LocalFogVolume_2dcf5862551c.slang"
#include "djk_shared/interface__VertexOut_a2adde2883a3.slang"
#include "djk_shared/interface__AdditiveVertexOut_6210ef4a41dd.slang"
#include "djk_shared/shadows__RasterGlassTriangle_33f089a0856e.slang"
#include "djk_shared/lighting__PbrMaterialSample_3c18a16d2f28.slang"

struct BevyIrradianceVolumeSample {
    float3 irradiance;
    float weight;
};
#include "djk_shared/simulation__WeatherSurfaceSettings_f4731c3033eb.slang"
#include "djk_shared/interface__LegacyStampGpu_f977b4c43425.slang"

struct NinjaSnowShading {
    float3 color_scale;
    float3 normal;
    float roughness;
    // Weather ground: absolute snow colour and its cover (0 on authored snow);
    // layer weights the snow normal/roughness over the material (1 on authored snow).
    float3 color;
    float cover;
    float layer;
    // Weather ground: the composite's unlit emissive and UE Specular input.
    float3 emissive;
    float specular;
    // Weather ground: water film left by melted snow (r_snowMelt 2).
    float3 melt_water;
};

struct VanillaWakePlanes {
    float4 info;
    float4 planes[8];
};
#include "djk_shared/simulation__djk_make_NinjaSnowShading_3a78ea083eff.slang"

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
#include "djk_shared/lighting__ENABLE_MAP_LIGHT_SIMULATION_a316a6de7905.slang"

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
#include "djk_shared/helpers__ENABLE_CLASSIC_RENDER_FLAGS_b3710a289cbc.slang"

#ifndef DJK_ENABLE_BAKED_SUN_RELIGHT
#define DJK_ENABLE_BAKED_SUN_RELIGHT false
#endif
static const bool ENABLE_BAKED_SUN_RELIGHT = DJK_ENABLE_BAKED_SUN_RELIGHT;

#ifndef DJK_ENABLE_RUNTIME_CELESTIAL
#define DJK_ENABLE_RUNTIME_CELESTIAL true
#endif
static const bool ENABLE_RUNTIME_CELESTIAL = DJK_ENABLE_RUNTIME_CELESTIAL;

#ifndef DJK_ENABLE_FORWARD_CLOUD_SHADOWS
#define DJK_ENABLE_FORWARD_CLOUD_SHADOWS false
#endif
static const bool ENABLE_FORWARD_CLOUD_SHADOWS = DJK_ENABLE_FORWARD_CLOUD_SHADOWS;
#include "djk_shared/forward_cloud_shadows.slang"
#ifndef DJK_ENABLE_WATER_CAUSTICS
#define DJK_ENABLE_WATER_CAUSTICS false
#endif
static const bool ENABLE_WATER_CAUSTICS = DJK_ENABLE_WATER_CAUSTICS;
#include "djk_shared/water_caustics.slang"
#include "djk_shared/tidewater_receiver.slang"

#ifndef DJK_ENABLE_STATIC_BSP_AO
#define DJK_ENABLE_STATIC_BSP_AO true
#endif
static const bool ENABLE_STATIC_BSP_AO = DJK_ENABLE_STATIC_BSP_AO;
#include "djk_shared/helpers__ENABLE_STATIC_BSP_AO_ATLAS_011ac3e99828.slang"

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
#include "djk_shared/lighting__ENABLE_DYNAMIC_LIGHT_DEBUG_2d86b738dfaa.slang"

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
#include "djk_shared/helpers__declarations_e614de9b1b35.slang"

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
#include "djk_shared/helpers__declarations_5d9000469ba1.slang"
#include "djk_shared/helpers__declarations_beff13033d21.slang"

[[vk::binding(28, 1)]] SamplerState pbr_sampler : register(s28, space1);
#include "djk_shared/helpers__declarations_e492c98ee280.slang"

[[vk::binding(31, 1)]] SamplerState detail_sampler : register(s31, space1);
#include "djk_shared/lighting__djk_length_dynamic_lights_f26f2946c413.slang"
#include "djk_shared/lighting__djk_length_light_clusters_e0cd6fc917ee.slang"

[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings : register(b2, space2);
#include "djk_shared/helpers__declarations_b52a265762d4.slang"
#include "djk_shared/helpers__declarations_5a112aabbaa4.slang"
#include "djk_shared/helpers__declarations_48a39985c058.slang"

[[vk::binding(12, 2)]] ConstantBuffer<VoxelProbeGiSettings> voxel_gi : register(b12, space2);
#include "djk_shared/helpers__declarations_ab81dffd159d.slang"

[[vk::binding(19, 2)]] Texture2D<float4> static_ao_atlas : register(t19, space2);
[[vk::binding(20, 2)]] Texture2DArray<float4> cached_world_atlas : register(t20, space2);
#include "djk_shared/helpers__cached_world_grid_86bd7646fd92.slang"
#include "djk_shared/helpers__declarations_1ba0094b6975.slang"
#include "djk_shared/helpers__djk_length_raster_glass_slots_29a24f414a34.slang"
#include "djk_shared/bsp_radiosity_normal_mapping.slang"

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

static const uint MATERIAL_FLAG_BAKED_ADDITIVE = 0x00080000u;

static const uint MATERIAL_FLAG_SKY_OVERLAY = 0x00100000u;
static const uint MATERIAL_FLAG_WEATHER_GROUND_OVERLAY = 0x00002000u;

static const uint MATERIAL_FLAG_ADDITIVE_ONE = 0x00200000u;

static const uint MATERIAL_FLAG_VERTEX_OVERLAY = 0x00400000u;

static const uint MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION = 0x00800000u;

static const uint MATERIAL_FLAG_ADDITIVE_CLAMP = 0x01000000u;

static const uint MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE = 0x02000000u;

static const uint MATERIAL_FLAG_VANILLA_WATER_WAKE = 0x04000000u;

static const uint MATERIAL_FLAG_LEGACY_CONSTANT_TINT = 0x08000000u;

static const uint MATERIAL_FLAG_ENCODED_MODULATION = 0x10000000u;

static const uint MATERIAL_SURFACE_KIND_SHIFT = 8u;

static const uint MAX_SURFACE_DEFORMATION_STAMPS = 32u;

static const uint FOOTPRINT_MODE_2D = 1u;

static const uint FOOTPRINT_MODE_3D = 2u;

static const uint FOOTPRINT_MODE_NINJA = 3u;

static const uint FOOTPRINT_MODE_NINJA_COMPOSITE = 4u;

static const uint MATERIAL_SNOW_WORD = 14u;

static const float JKA_MARK_RADIUS = 6.0;

[[vk::binding(21, 1)]] ConstantBuffer<SurfaceDeformationUniform> surface_deformation : register(b21, space1);
#include "djk_shared/helpers__declarations_a0521a005c06.slang"

#define stock_footstep_sampler additive_clamp_sampler
#include "djk_shared/helpers__declarations_f084fec00d18.slang"
#include "djk_shared/helpers__declarations_cf7f9476d6b6.slang"
#include "djk_shared/bsp_material_value.slang"
#include "djk_shared/materials__djk_value_additive_stage1_5475d538b17e.slang"

uint material_flags();

uint material_flags_w();

uint material_tc_gen();

bool material_alpha_rejects(float alpha);

float static_ao_visibility(float ao, float2 uv);

float wave_noise(float t);

float wave_value(uint func, float4 p, float time);

float rgb_wave_glow(uint func, float4 p, float time);

bool jk2_encoded_wave();

float rgb_wave_color(uint func, float4 p, float time);

float shader_stage_time();

float4 apply_wave_gens(float4 color);

float3 pbr_lightgrid_uvw(float3 position, float3 origin, float3 inverse_size, float3 bounds);

float3 pbr_lightgrid_direction(float3 encoded, float3 geometric_normal);

float q3map_effective_distance(PointLight light, float distance_to_light);

float q3map_surface_angle(PointLight light, float ndotl);

float local_light_attenuation(PointLight light, float distance_to_light);

float q3map_light_scalar(PointLight light, float distance_to_light, float surface_angle);

bool q3map_fast_contribution_visible(float light_scalar);

float local_light_surface_scale(PointLight light);

float3x3 geometric_frame(VertexOut input);

float3x3 cotangent_frame(VertexOut input);

float4 companion_sample_height(float2 uv, float2 uv_dx, float2 uv_dy);

float4 companion_sample_normal(float2 uv);

float2 parallax_uv(VertexOut input, float3x3 shared_frame);

float3 cotangent_normal(VertexOut input, float2 uv, float3x3 shared_frame);
#include "djk_shared/shadows__sample_shadow_map_bevy_hardware_4c0919a62d71.slang"
#include "djk_shared/bsp_cascade_sampling_declarations.slang"

float shader_sun_sky_admission(VertexOut input, int cascade);

float cascaded_shadow_visibility(VertexOut input, float3 normal);

ClusterRecord cluster_for_fragment(VertexOut input);
#include "djk_shared/shadows__sample_local_shadow_visibility_56ebb19ac19a.slang"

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
#include "djk_shared/lighting__default_pbr_surface_5e42d50d375c.slang"

BevyIrradianceVolumeSample bevy_irradiance_volume_light(float3 world_position, float3 N);

float3x3 rnm_frame(float3 n);

float3 cached_world_layer(float2 uv, uint layer);
#include "djk_shared/helpers__cached_world_indirect_50a838c6d6ae.slang"

float3 rnm_layer(float2 uv, int layer);

float3 surfel_atlas_layer(float2 uv);

float4 rc_probe_irradiance(float3 position, float3 n);

bool rc_probe_covers(VertexOut input);

bool rc_receiver_covered(VertexOut input);
#include "djk_shared/helpers__voxel_probe_indirect_395fea93b504.slang"
#include "djk_shared/lighting__clustered_dynamic_light_pbr_6982b7830cf6.slang"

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

bool material_matches_planar_plane(float4 selected_plane);

int planar_slot_for_surface(VertexOut input, bool promoted_environment);

float4 load_planar_texel(int2 pixel, int2 maximum, int slot);

float4 sample_planar_reflection(float2 fragment_position, int slot, bool soften_environment);

float baked_luminance(float3 rgb);

float old_sun_texel_visible(int2 pixel, float receiver_depth, float sky_receiver_depth, float depth_bias);

float original_sun_visibility(VertexOut input, float3 normal);

float3 baked_sky_overlay_gain(float2 uv);
float3 relit_environment_overlay_gain(float2 uv, float3 position, float3 normal);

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

float4 additive_stage_tint(Material m, float4 vertex_color, bool encoded_tint);
#include "djk_shared/screen__additive_weighted_sample_5c8dad81c466.slang"

float4 additive_fused_contributions(AdditiveVertexOut input, uint count);

float4 promoted_glass(VertexOut input, bool front);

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
#include "djk_shared/simulation__weather_sample_field_ce8903a41c91.slang"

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
#include "djk_shared/simulation__weather_surface_coat_2eb01a880b22.slang"

float3 weather_sun_glint(VertexOut input, WeatherSurfaceResponse weather);

float2 ocean_sky_uv(float s, float t);

float3 sample_map_sky_renderer(float3 direction, float roughness);

uint surface_material_id(uint material_word);

bool is_authored_snow(uint material_word);

bool ninja_snow_composite_mode();

float ninja_snow_weight(float3 position);
#include "djk_shared/simulation__ninja_snow_material_bf84f2072180.slang"

float4 ninja_snow_apply_albedo(float4 base, NinjaSnowShading snow);

bool xz_inside_bounds(float2 position, float4 bounds);

float3x3 footprint_basis(LegacyStampGpu stamp);

float4 sample_stock_footprint(uint kind, float2 uv);

float4 shade_stock_2d_footprints(float3 world_position, float4 color);

float2 snowflow_uv(float2 world_xz);

float snowflow_falloff(float2 world_xz);

float4 snowflow_sample_uv(float2 uv);

float snowflow_hash21(float2 p);

float2 snowflow_grad2(float2 i);

float snowflow_noise2(float2 p);
#include "djk_shared/simulation__surface_deformation_should_discard_d12a8dfd41c7.slang"

float4 shade_snowflow_state(float3 world_position, float4 color);
#include "djk_shared/simulation__shade_surface_deformation_223cde7efa03.slang"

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
#include "djk_shared/materials__material_flags_1a08c89bf4d5.slang"
#include "djk_shared/helpers__static_ao_visibility_eab626ba1c22.slang"
#include "djk_shared/water__wave_noise_5e083e0f1151.slang"


bool jk2_encoded_wave() {
return (camera.render_flags.y & 524288u) != 0u;
}
#include "djk_shared/water__rgb_wave_color_322b25ebbbdb.slang"
#include "djk_shared/water__apply_wave_gens_02ef0d43f4b2.slang"
#include "djk_shared/lighting__pbr_lightgrid_uvw_0af937b4b0ab.slang"
#include "djk_shared/helpers__q3map_effective_distance_beb747b7d038.slang"
#include "djk_shared/bsp_light_attenuation_enhanced.slang"
#include "djk_shared/lighting__q3map_light_scalar_f6b5618c793d.slang"
#include "djk_shared/lighting__local_light_surface_scale_af2e13e688de.slang"
#include "djk_shared/helpers__geometric_frame_49d426417981.slang"
#include "djk_shared/bsp_cascade_sampling.slang"
#include "djk_shared/helpers__cluster_for_fragment_d376d41a015b.slang"
#include "djk_shared/bsp_local_shadow_sampling.slang"
#include "djk_shared/shadows__local_light_shadow_visibility_f88e35cea001.slang"
#include "djk_shared/helpers__baked_local_moving_visibility_92a5914c241d.slang"
#include "djk_shared/helpers__raster_glass_throughput_7da926dd32e4.slang"
#include "djk_shared/shadows__sun_shadow_transmission_375825185c93.slang"
#include "djk_shared/shadows__local_light_shadow_rgb_beee33a19ccf.slang"
#include "djk_shared/bsp_emitter_visibility.slang"
#include "djk_shared/lighting__quad_light_7b8b8bcd24e7.slang"


bool dynamic_light_debug_enabled() {
return (lighting_settings.feature_flags.z & 0x100u) != 0u;
}
#include "djk_shared/lighting__runtime_dynamic_light_debug_cb064aaeaddb.slang"
#include "djk_shared/lighting__openjk_dlight_fallback_texel_f8cc7f9b071e.slang"
#include "djk_shared/lighting__clustered_dynamic_light_legacy_1c184100ad0e.slang"
#include "djk_shared/lighting__geometry_schlick_ggx_ee6b9103ca30.slang"
#include "djk_shared/bsp_pbr_material.slang"
#include "djk_shared/lighting__default_pbr_surface_19d92cae9929.slang"
#include "djk_shared/lighting__bevy_irradiance_volume_light_695b9869357a.slang"
#include "djk_shared/helpers__cached_world_layer_f5979104bc6a.slang"
#include "djk_shared/lighting__rnm_layer_af9d8151068d.slang"
#include "djk_shared/lighting__clustered_dynamic_light_pbr_1b05605e5c10.slang"
#include "djk_shared/helpers__legacy_srgb_channel_to_linear_fdf82c38e77c.slang"
#include "djk_shared/bsp_fog_apply_enhanced.slang"
#include "djk_shared/atmosphere__legacy_fog_dither_alpha_188bb9a7dd75.slang"
#include "djk_shared/bsp_fog_separate_enhanced.slang"
#include "djk_shared/materials__material_matches_planar_plane_54f4de31818d.slang"
#include "djk_shared/bsp_remove_baked_sun.slang"
#include "djk_relight/bsp_light_surface_family.slang"


#include "djk_surface/bsp_surface_family.slang"
#include "djk_shared/lighting__fs_legacy_dlight_pass_1ab2a567d5fb.slang"
#include "djk_shared/helpers__legacy_additive_source_594129e1c150.slang"
#include "djk_shared/helpers__legacy_rgb_output_1493a899f162.slang"
#include "djk_shared/helpers__uses_legacy_constant_tint_1d311260b692.slang"
#include "djk_shared/bsp_legacy_constant_sample.slang"


bool encoded_modulation_stage() {
return (material_flags_w() & MATERIAL_FLAG_ENCODED_MODULATION) != 0u;
}
#include "djk_shared/helpers__legacy_encoded_modulate_354f9b03c5fa.slang"
#include "djk_shared/helpers__jk2_fast_encode_2b0052f16a96.slang"
#include "djk_shared/lighting__implicit_lightmap_rgb_75c089c77bab.slang"
#include "djk_shared/materials__classic_three_stage_rgb_69baf56e21f0.slang"
#include "djk_shared/materials__fs_legacy_srgb_three_stage_e9259caf9487.slang"


float additive_time(Material m) {
let elapsed = camera.camera_pos_time.w - m.params.w;
    return djk_select(elapsed, min(elapsed, m.vector_t.w), m.vector_t.w > 0.0);
}

#include "djk_shared/materials__additive_transform_uv_b349fd900803.slang"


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
#include "djk_shared/screen__additive_weighted_sample_375062812522.slang"
#include "djk_shared/helpers__fs_additive_fused2_f5c536d73ec6.slang"
#include "djk_shared/materials__competitive_one_stage_a253974f6f17.slang"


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
#include "djk_shared/atmosphere__fs_legacy_fog_pass_d91d73933a4f.slang"


[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
return float4(0.0, 1.0, 0.0, 1.0);
}
#include "djk_shared/simulation__weather_hash12_51f84fadcf12.slang"
#include "djk_shared/materials__surface_material_id_240cf84f3f14.slang"
#include "djk_shared/simulation__ninja_snow_material_ffdfaa6a4b91.slang"
#include "djk_shared/simulation__snowflow_uv_f22a6b55e35d.slang"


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
#include "djk_shared/water__vanilla_wake_normal_b6e669b9ac86.slang"
#include "djk_shared/lighting__static_sun_lightmap_receiver_216f839f2c06.slang"
#include "djk_shared/helpers__adaptive_sun_lookup_impl_132ac14f9672.slang"
#include "djk_shared/helpers__static_csm_composed_sun_677601a66ee7.slang"


bool lamp_raster_receiver_culling_safe() {
return true;
}
#include "djk_shared/screen__sample_baked_local_602b0519b12b.slang"
