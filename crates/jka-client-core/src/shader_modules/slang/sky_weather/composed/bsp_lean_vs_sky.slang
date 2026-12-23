// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.bsp_lean.wgsl.vs_sky
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_8[8];
#include "djk_shared/interface__VertexIn_fb8c6b4c3b4d.slang"
#include "djk_shared/interface__VertexOut_4c5c3d989311.slang"

#ifndef DJK_ENABLE_PLANAR_REFLECTIONS
#define DJK_ENABLE_PLANAR_REFLECTIONS false
#endif
static const bool ENABLE_PLANAR_REFLECTIONS = DJK_ENABLE_PLANAR_REFLECTIONS;
#include "djk_shared/interface__Camera_eb1dd4ff6efe.slang"

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;
#include "djk_shared/simulation__ENABLE_SURFACE_DEFORMATION_7673edbb4def.slang"
#include "djk_shared/interface__LegacyStampGpu_15263a3d7c3e.slang"

static const uint FOOTPRINT_MODE_NINJA_COMPOSITE = 4u;

bool ninja_snow_composite_mode() {
    return surface_deformation.header.y == FOOTPRINT_MODE_NINJA_COMPOSITE;
}

static const uint MATERIAL_SURFACE_KIND_SHIFT = 8u;
#include "djk_shared/materials__surface_material_id_b4e62567f97f.slang"

static const uint MATERIAL_SNOW_WORD = 14u;

bool is_authored_snow(uint material_word) { return surface_material_id(material_word) == MATERIAL_SNOW_WORD; }

static const uint FOOTPRINT_MODE_NINJA = 3u;
#include "djk_shared/simulation__ninja_snow_vertex_offset_764ef2e10ef0.slang"

static const uint FOOTPRINT_MODE_3D = 2u;
#include "djk_shared/simulation__snowflow_falloff_44b6199e2be2.slang"

[[vk::binding(25, 1)]] Texture2D<float4> snowflow_field_0;

[[vk::binding(27, 1)]] SamplerState snowflow_field_sampler;

[[vk::binding(26, 1)]] Texture2D<float4> snowflow_field_1;
#include "djk_shared/simulation__snowflow_sample_uv_60e7b8b90ec6.slang"
#include "djk_shared/materials__Material_620f86f64d48.slang"

[[vk::binding(4, 1)]] ConstantBuffer<Material> material;

#ifndef DJK_MATERIAL_KEY_FLAGS_W_MASK
#define DJK_MATERIAL_KEY_FLAGS_W_MASK 0u
#endif
static const uint MATERIAL_KEY_FLAGS_W_MASK = DJK_MATERIAL_KEY_FLAGS_W_MASK;

#ifndef DJK_MATERIAL_KEY_FLAGS_W
#define DJK_MATERIAL_KEY_FLAGS_W 0u
#endif
static const uint MATERIAL_KEY_FLAGS_W = DJK_MATERIAL_KEY_FLAGS_W;
#include "djk_shared/materials__material_flags_w_7e8001b37fed.slang"

static const uint MATERIAL_FLAG_FOLIAGE_WIND = 0x00040000u;

[[vk::binding(1, 0)]] Texture2D<float4> foliage_wind_noise;

[[vk::binding(2, 0)]] SamplerState foliage_wind_sampler;
#include "djk_shared/simulation__foliage_noise_position_ccfb7d7a44d4.slang"

#ifndef DJK_MATERIAL_KEY_TC_GEN
#define DJK_MATERIAL_KEY_TC_GEN 4294967295u
#endif
static const uint MATERIAL_KEY_TC_GEN = DJK_MATERIAL_KEY_TC_GEN;
#include "djk_shared/materials__material_tc_gen_72d5ea53948e.slang"
#include "djk_shared/materials__shader_stage_time_27f2f3f677f3.slang"
#include "djk_shared/materials__generated_uv_f2bcca1cab71.slang"

static const uint MATERIAL_FLAG_BAKED_ADDITIVE = 0x00080000u;
#include "djk_shared/interface__baked_additive_vertex_gain_8697ce7b93dd.slang"

#ifndef DJK_ENABLE_BAKED_SUN_RELIGHT
#define DJK_ENABLE_BAKED_SUN_RELIGHT false
#endif
static const bool ENABLE_BAKED_SUN_RELIGHT = DJK_ENABLE_BAKED_SUN_RELIGHT;

[[vk::binding(16, 2)]] StructuredBuffer<uint> legacy_dlight_surface_masks;
#include "djk_shared/lighting__djk_count_legacy_dlight_surface_masks_4281e6cd0104.slang"
static const bool ENABLE_VERTEX_DLIGHTS = DJK_ENABLE_VERTEX_DLIGHTS;
#include "djk_shared/lighting__LightingSettings_ab4bcbf679da.slang"

[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings;
#include "djk_shared/lighting__PointLight_1a824a60202a.slang"

[[vk::binding(0, 2)]] StructuredBuffer<PointLight> dynamic_lights;
#include "djk_shared/helpers__emitter_visibility_a7b4ee65aba7.slang"
#include "djk_shared/lighting__local_light_attenuation_6c0f8ec232c6.slang"
#include "djk_shared/lighting__ENABLE_MAP_LIGHT_SIMULATION_a316a6de7905.slang"
#include "djk_shared/lighting__local_light_surface_scale_30466abfc548.slang"
#include "djk_shared/lighting__transient_vertex_dlight_afd0874703f8.slang"

#ifndef DJK_MATERIAL_KEY_FLAGS_MASK
#define DJK_MATERIAL_KEY_FLAGS_MASK 0u
#endif
static const uint MATERIAL_KEY_FLAGS_MASK = DJK_MATERIAL_KEY_FLAGS_MASK;

#ifndef DJK_MATERIAL_KEY_FLAGS
#define DJK_MATERIAL_KEY_FLAGS 0u
#endif
static const uint MATERIAL_KEY_FLAGS = DJK_MATERIAL_KEY_FLAGS;
#include "djk_shared/materials__material_flags_603b55652790.slang"

static const uint MATERIAL_FLAG_NORMAL_MAP = 0x00000008u;

static const uint MATERIAL_FLAG_ROUGHNESS_MAP = 0x00000010u;

static const uint MATERIAL_FLAG_METALLIC_MAP = 0x00000040u;

static const uint MATERIAL_FLAG_SPECULAR_MAP = 0x00000080u;

#ifndef DJK_PBR_VERTEX_LIGHTGRID
#define DJK_PBR_VERTEX_LIGHTGRID false
#endif
static const bool PBR_VERTEX_LIGHTGRID = DJK_PBR_VERTEX_LIGHTGRID;

#ifndef DJK_ENABLE_PBR
#define DJK_ENABLE_PBR false
#endif
static const bool ENABLE_PBR = DJK_ENABLE_PBR;

#ifndef DJK_ENABLE_DELUXE
#define DJK_ENABLE_DELUXE true
#endif
static const bool ENABLE_DELUXE = DJK_ENABLE_DELUXE;
#include "djk_shared/lighting__StaticLightGridSettings_c941ee31738d.slang"

static const uint MATERIAL_FLAG_IMPLICIT_LIGHTMAP = 0x00000002u;

static const uint MATERIAL_FLAG_VERTEX_LIT = 0x00020000u;
#include "djk_shared/lighting__pbr_lightgrid_uvw_3a9750693d56.slang"

[[vk::binding(6, 2)]] Texture3D<float4> static_lightgrid_direction;

[[vk::binding(8, 2)]] SamplerState static_lightgrid_sampler;
#include "djk_shared/lighting__pbr_lightgrid_direction_a831da4205be.slang"
static const bool ENABLE_LEGACY_DLIGHTS = DJK_ENABLE_LEGACY_DLIGHTS;
#include "djk_shared/interface__world_vertex_c740f388970a.slang"
#include "djk_shared/interface__sky_vertex_0ae0a47f3dfd.slang"

[shader("vertex")]
VertexOut vs_sky(VertexIn input, uint instance_index : SV_InstanceID) {
    return sky_vertex(input, instance_index, 0xffffffffu);
}
