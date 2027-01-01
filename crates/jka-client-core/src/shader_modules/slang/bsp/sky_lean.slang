// WP01 full source candidate; sky_lean.wgsl
// WGSL column vectors represented as Slang rows. Compile with -matrix-layout-row-major.
// Only requested BSP entry points emitted; shared helpers retain original code.
#include "full_compat.slang"
#include "djk_shared/interface__Camera_b89b434d6011.slang"
#include "djk_shared/materials__Material_620f86f64d48.slang"
#include "djk_shared/lighting__PointLight_84e6ace4ea39.slang"
#include "djk_shared/interface__VertexIn_fb8c6b4c3b4d.slang"
#include "djk_shared/interface__VertexOut_c33f345071b0.slang"

struct VertexLightgridSample {
    float4 direction;
    float4 lighting;
};

struct SkyBoxOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

struct SkyCloudOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 color : TEXCOORD1;
};
#include "djk_shared/interface__LegacyStampGpu_f977b4c43425.slang"

#ifndef DJK_ENABLE_PBR
#define DJK_ENABLE_PBR false
#endif
static const bool ENABLE_PBR = DJK_ENABLE_PBR;
#include "djk_shared/lighting__ENABLE_MAP_LIGHT_SIMULATION_4dccb629b616.slang"
static const bool ENABLE_LEGACY_DLIGHTS = DJK_ENABLE_LEGACY_DLIGHTS;

#ifndef DJK_ENABLE_VERTEX_DLIGHTS
#define DJK_ENABLE_VERTEX_DLIGHTS false
#endif
static const bool ENABLE_VERTEX_DLIGHTS = DJK_ENABLE_VERTEX_DLIGHTS;


#ifndef DJK_ENABLE_PLANAR_REFLECTIONS
#define DJK_ENABLE_PLANAR_REFLECTIONS false
#endif
static const bool ENABLE_PLANAR_REFLECTIONS = DJK_ENABLE_PLANAR_REFLECTIONS;

#ifndef DJK_PBR_VERTEX_LIGHTGRID
#define DJK_PBR_VERTEX_LIGHTGRID false
#endif
static const bool PBR_VERTEX_LIGHTGRID = DJK_PBR_VERTEX_LIGHTGRID;

#ifndef DJK_ENABLE_BAKED_SUN_RELIGHT
#define DJK_ENABLE_BAKED_SUN_RELIGHT false
#endif
static const bool ENABLE_BAKED_SUN_RELIGHT = DJK_ENABLE_BAKED_SUN_RELIGHT;

#ifndef DJK_ENABLE_DELUXE
#define DJK_ENABLE_DELUXE true
#endif
static const bool ENABLE_DELUXE = DJK_ENABLE_DELUXE;

#ifndef DJK_ENABLE_DYNAMIC_LIGHT_DEBUG
#define DJK_ENABLE_DYNAMIC_LIGHT_DEBUG true
#endif
static const bool ENABLE_DYNAMIC_LIGHT_DEBUG = DJK_ENABLE_DYNAMIC_LIGHT_DEBUG;

#ifndef DJK_ENABLE_SKY_DEBUG
#define DJK_ENABLE_SKY_DEBUG true
#endif
static const bool ENABLE_SKY_DEBUG = DJK_ENABLE_SKY_DEBUG;

#ifndef DJK_ENABLE_SURFACE_DEFORMATION
#define DJK_ENABLE_SURFACE_DEFORMATION true
#endif
static const bool ENABLE_SURFACE_DEFORMATION = DJK_ENABLE_SURFACE_DEFORMATION;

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

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);

[[vk::binding(0, 1)]] Texture2D<float4> base_texture : register(t0, space1);

[[vk::binding(1, 1)]] SamplerState base_sampler : register(s1, space1);

[[vk::binding(4, 1)]] ConstantBuffer<Material> material : register(b4, space1);

[[vk::binding(5, 1)]] Texture2D<float4> sky_rt : register(t5, space1);

[[vk::binding(6, 1)]] Texture2D<float4> sky_bk : register(t6, space1);

[[vk::binding(7, 1)]] Texture2D<float4> sky_lf : register(t7, space1);

[[vk::binding(8, 1)]] Texture2D<float4> sky_ft : register(t8, space1);

[[vk::binding(9, 1)]] Texture2D<float4> sky_up : register(t9, space1);

[[vk::binding(10, 1)]] Texture2D<float4> sky_dn : register(t10, space1);

[[vk::binding(11, 1)]] SamplerState sky_sampler : register(s11, space1);
#include "djk_shared/lighting__djk_length_dynamic_lights_da5736280a8d.slang"
#include "djk_shared/lighting__djk_length_legacy_dlight_surface_masks_127a579a59fd.slang"

static const uint MATERIAL_FLAG_RGB_VERTEX = 0x00000001u;

static const uint MATERIAL_FLAG_IMPLICIT_LIGHTMAP = 0x00000002u;

static const uint MATERIAL_FLAG_NORMAL_MAP = 0x00000008u;

static const uint MATERIAL_FLAG_ROUGHNESS_MAP = 0x00000010u;

static const uint MATERIAL_FLAG_METALLIC_MAP = 0x00000040u;

static const uint MATERIAL_FLAG_SPECULAR_MAP = 0x00000080u;

static const uint MATERIAL_FLAG_VERTEX_LIT = 0x00020000u;

static const uint MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX = 0x00080000u;

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

static const uint MATERIAL_FLAG_RGB_WAVE = 0x08000000u;

static const uint MATERIAL_FLAG_ALPHA_WAVE = 0x10000000u;

static const uint MATERIAL_FLAG_SKYBOX = 0x00000001u;

static const uint MATERIAL_SURFACE_KIND_MASK = 0x00001f00u;

static const uint MATERIAL_FLAG_FOLIAGE_WIND = 0x00040000u;

static const uint MATERIAL_FLAG_BAKED_ADDITIVE = 0x00080000u;

static const uint MATERIAL_FLAG_WORLD_SPECULAR_ALPHA = 0x20000000u;

static const uint MATERIAL_SURFACE_KIND_SHIFT = 8u;
#include "djk_shared/helpers__declarations_cf6d62214218.slang"

static const uint FOOTPRINT_MODE_3D = 2u;

static const uint FOOTPRINT_MODE_NINJA = 3u;

static const uint FOOTPRINT_MODE_NINJA_COMPOSITE = 4u;

static const uint MATERIAL_SNOW_WORD = 14u;
#include "djk_shared/helpers__declarations_da6436bf6782.slang"
#include "djk_shared/bsp_material_value.slang"

float tc_stretch_wave(uint kind, float phase);

uint material_flags();

uint material_flags_w();

uint material_tc_gen();

bool material_alpha_rejects(float alpha);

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

float3 pbr_lightgrid_uvw(float3 position, float3 origin, float3 inverse_size, float3 bounds);

float3 pbr_lightgrid_direction(float3 encoded, float3 geometric_normal);

VertexLightgridSample sample_vertex_static_lightgrid(float3 world_position, float3 geometric_normal);

float local_light_attenuation(PointLight light, float distance_to_light);

float local_light_surface_scale(PointLight light);

float3 transient_vertex_dlight(float3 world_position, float3 world_normal);

float4 baked_additive_vertex_gain(float4 color, float packed_rgb);

VertexOut world_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id);

VertexOut sky_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id);

float emitter_visibility(PointLight light, float3 direction_to_light);

bool dynamic_light_debug_enabled();

float3 jk2_fast_encode(float3 djk_linear);

float3 jk2_fast_decode(float3 encoded);

float2 sky_uv(float s, float t);

float2 sky_cloud_uv(float3 d, float height);

float4 sky_cloud_stage_color(float4 vertex_color);

float4 vanilla_sky_night_tone(float4 color);

float4 sky_cloud_color(VertexOut input, float3 d);

float4 sample_outer_sky(float3 d);

float4 sample_outer_sky_raw(float3 d);

float4 sample_sky_cost_probe(float3 d, uint probe);

float3 sky_box_direction(uint face, float p, float q);

float4 sky_box_clip(float3 d);

SkyBoxOut sky_box_vertex(uint face, uint vertex_index);

float4 outer_sky_identity_light(float4 color);

float2 sky_box_uv(float2 uv);

float3 foliage_noise_position(float3 position, float4 wind, float variation);

float3 foliage_wind_position(float3 position, uint material_word, float4 wind);

uint surface_material_id(uint material_word);

bool is_authored_snow(uint material_word);

bool ninja_snow_composite_mode();

float ninja_snow_weight(float3 position);

float3 ninja_snow_vertex_offset(float3 position, float3 normal);

float2 snowflow_uv(float2 world_xz);

float snowflow_falloff(float2 world_xz);

float4 snowflow_sample_uv(float2 uv);

float4 snowflow_sample(float2 world_xz);

float snowflow_filtered_height(float2 world_xz);

float3 snowflow_deformed_normal(float3 world_position, float3 base_normal);
#include "djk_shared/simulation__deform_surface_deformation_vertex_568254be9a83.slang"

float star_nest_display_to_linear(float channel);

float4 experimental_star_nest_sky(float3 jka_direction);
#include "djk_shared/bsp_tcmod_wave.slang"
#include "djk_shared/materials__material_flags_1a08c89bf4d5.slang"
#include "djk_shared/lighting__world_specular_alpha_b2e8b21445e0.slang"
#include "djk_shared/water__wave_noise_5e083e0f1151.slang"


bool jk2_encoded_wave() {
return (camera.render_flags.y & 524288u) != 0u;
}
#include "djk_shared/water__rgb_wave_color_322b25ebbbdb.slang"
#include "djk_shared/water__apply_wave_gens_02ef0d43f4b2.slang"
#include "djk_shared/bsp_tcmods.slang"
#include "djk_shared/bsp_tcgen.slang"
#include "djk_shared/lighting__pbr_lightgrid_uvw_0af937b4b0ab.slang"
#include "djk_shared/lighting__sample_vertex_static_lightgrid_c15561c728f4.slang"
#include "djk_shared/bsp_light_attenuation_lean.slang"
#include "djk_shared/lighting__local_light_surface_scale_af2e13e688de.slang"
#include "djk_shared/lighting__transient_vertex_dlight_8ea9b4ca169e.slang"
#include "djk_shared/interface__baked_additive_vertex_gain_ef6f2f5b2dc5.slang"
// No snow lies in the sky (deep_snow.slang).
static const bool ENABLE_DEEP_SNOW = false;
bool deep_snow_flagged(uint material_word) { return false; }
float3 deep_snow_vertex(float3 position, uint material_word, uint instance_index) { return position; }
#include "djk_shared/interface__world_vertex_065397e19572.slang"
#include "djk_shared/interface__sky_vertex_9ebae43a802e.slang"


[shader("vertex")]
VertexOut vs_sky(VertexIn input, uint instance_index : SV_InstanceID) {
return sky_vertex(input, instance_index, 0xffffffffu);
}


[shader("vertex")]
VertexOut vs_sky_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return sky_vertex(input, instance_index, legacy_dlight_surface_id);
}
#include "djk_shared/bsp_emitter_visibility.slang"


bool dynamic_light_debug_enabled() {
return (lighting_settings.feature_flags.z & 0x100u) != 0u;
}
#include "djk_shared/helpers__jk2_fast_encode_2b0052f16a96.slang"


float2 sky_uv(float s, float t) {
return clamp(float2((s + 1.0) * 0.5, (1.0 - t) * 0.5), float2(0.001), float2(0.999));
}


float2 sky_cloud_uv(float3 d, float height) {
let radius = 4096.0;
    let dd = dot(d, d);
    let discriminant = d.z * d.z * radius * radius + dd * (2.0 * radius * height + height * height);
    let p = (-2.0 * d.z * radius + 2.0 * sqrt(discriminant)) / (2.0 * dd);
    var v = d * p;
    v.z = v.z + radius;
    v = normalize(v);
    return float2(acos(clamp(v.x, -1.0, 1.0)), acos(clamp(v.y, -1.0, 1.0)));
}


float4 sky_cloud_stage_color(float4 vertex_color) {
var stage_color = material.color;
    if (((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
        stage_color = float4(stage_color.rgb * vertex_color.rgb, stage_color.a);
    } else if (((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u)) {
        stage_color = float4(stage_color.rgb * (float3(1.0) - vertex_color.rgb), stage_color.a);
    }
    if (((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * vertex_color.a;
    } else if (((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * (1.0 - vertex_color.a);
    }
    return apply_wave_gens(stage_color);
}


float4 vanilla_sky_night_tone(float4 authored) {
    var color = authored;
    // runtime_sun_direction.w: night 0..1, plus 2 per 1/64 of rain overcast (r_rainWeatherLight).
    let packed = max(lighting_settings.runtime_sun_direction.w, 0.0);
    let overcast = saturate(floor(packed * 0.5) / 64.0);
    if (overcast > 0.0) {
        let grey = dot(color.rgb, float3(0.2126, 0.7152, 0.0722)) * float3(0.90, 0.96, 1.04) * (1.0 - 0.38 * overcast);
        color = float4(lerp(color.rgb, grey, 0.85 * overcast), color.a);
    }
    let night = clamp(packed - 2.0 * floor(packed * 0.5), 0.0, 1.0);
    if ((night <= 0.0)) { return color; }
    let luminance = dot(color.rgb, float3(0.2126, 0.7152, 0.0722));
    let muted = lerp(color.rgb, float3(luminance), night * 0.35);
    let night_gain = lerp(float3(1.0), float3(0.0125, 0.01875, 0.03), float3(night));
    return float4(muted * night_gain, color.a);
}


float4 sky_cloud_color(VertexOut input, float3 d) {
let a = abs(d);
    if ((d.z < 0.0 && a.z >= a.x && a.z >= a.y)) {
        discard;
    }
    let uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), float3(0.0));
    let base = textureSample(base_texture, base_sampler, uv) * sky_cloud_stage_color(input.color);
    if (((material.params.x > 0.0 && base.a < material.params.x || material.params.x < 0.0 && base.a >= -material.params.x))) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}


float4 sample_outer_sky(float3 d) {
return outer_sky_identity_light(sample_outer_sky_raw(d));
}


float4 sample_outer_sky_raw(float3 d) {
let a = abs(d);
    if ((a.x >= a.y && a.x >= a.z)) {
        let inv = 1.0 / max(a.x, 0.0000001);
        if ((d.x >= 0.0)) {
            return textureSample(sky_rt, sky_sampler, sky_uv(-d.y * inv, d.z * inv));
        }
        return textureSample(sky_lf, sky_sampler, sky_uv(d.y * inv, d.z * inv));
    }
    if ((a.y >= a.x && a.y >= a.z)) {
        let inv = 1.0 / max(a.y, 0.0000001);
        if ((d.y >= 0.0)) {
            return textureSample(sky_bk, sky_sampler, sky_uv(d.x * inv, d.z * inv));
        }
        return textureSample(sky_ft, sky_sampler, sky_uv(-d.x * inv, d.z * inv));
    }
    let inv = 1.0 / max(a.z, 0.0000001);
    if ((d.z >= 0.0)) {
        return textureSample(sky_up, sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return textureSample(sky_dn, sky_sampler, sky_uv(-d.y * inv, d.x * inv));
}


float4 sample_sky_cost_probe(float3 d, uint probe) {
if ((probe == 1u)) {
        return float4(0.2, 0.4, 0.6, 1.0);
    }
    if ((probe == 2u)) {
        return textureSample(sky_rt, sky_sampler, float2(0.5, 0.5));
    }
    if ((probe == 3u)) {
        let inv = 1.0 / max(abs(d.z), 0.0000001);
        return textureSample(sky_up, sky_sampler, sky_uv(-d.y * inv, -d.x * inv));
    }
    return sample_outer_sky(d);
}


[shader("fragment")]
float4 fs_sky_outer(VertexOut input) : SV_Target0 {
if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        return float4(0.012, 0.012, 0.012, 1.0);
    }
    let direction = float3(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y);
    if ((ENABLE_SKY_DEBUG)) {
        let probe = (camera.render_flags.y >> 8u) & 3u;
        if ((probe != 0u)) { return sample_sky_cost_probe(direction, probe); }
        if (((camera.render_flags.y & 2u) != 0u)) {
            return experimental_star_nest_sky(normalize(direction));
        }
    }
    return sample_outer_sky(direction);
}


[shader("fragment")]
float4 fs_sky(VertexOut input) : SV_Target0 {
if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        return float4(0.012, 0.012, 0.012, 1.0);
    }
    
    let raw_direction = float3(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y);
    if ((ENABLE_SKY_DEBUG)) {
        let probe = (camera.render_flags.y >> 8u) & 3u;
        if ((probe != 0u && material_tc_gen() != 4u && (material_flags_w() & MATERIAL_FLAG_SKYBOX) != 0u)) {
            return sample_sky_cost_probe(raw_direction, probe);
        }
    }
    let d = normalize(raw_direction);
    
    
    
    if ((ENABLE_SKY_DEBUG && (camera.render_flags.y & 2u) != 0u)) {
        if ((material_tc_gen() == 4u)) { discard; }
        return experimental_star_nest_sky(d);
    }
    if ((material_tc_gen() == 4u)) {
        
        return sky_cloud_color(input, d);
    }
    if (((material_flags_w() & MATERIAL_FLAG_SKYBOX) == 0u)) {
        
        
        discard;
    }

    return sample_outer_sky(d);
}
#include "djk_shared/helpers__sky_box_direction_065d73294280.slang"


SkyBoxOut sky_box_vertex(uint face, uint vertex_index) {
float2 corners[6] = {
        float2(-1.0, -1.0), float2(1.0, -1.0), float2(1.0, 1.0),
        float2(-1.0, -1.0), float2(1.0, 1.0), float2(-1.0, 1.0)};
    let pq = corners[vertex_index];
    SkyBoxOut djk_out = (SkyBoxOut)0;
    djk_out.clip_position = sky_box_clip(sky_box_direction(face, pq.x, pq.y));
    djk_out.uv = float2((pq.x + 1.0) * 0.5, (1.0 - pq.y) * 0.5);
    return djk_out;
}


[shader("vertex")]
SkyCloudOut vs_sky_cloud(uint vertex_index : SV_VertexID, uint face : SV_InstanceID) {
uint2 corners[6] = {
        uint2(0u, 0u), uint2(1u, 0u), uint2(1u, 1u),
        uint2(0u, 0u), uint2(1u, 1u), uint2(0u, 1u)};
    let cell = vertex_index / 6u;
    let grid = uint2(cell % 8u, cell / 8u) + corners[vertex_index % 6u];
    let p = float(grid.x) * 0.25 - 1.0;
    let q = float(grid.y) * 0.25 - 1.0;
    let d = sky_box_direction(face, p, q);
    SkyCloudOut djk_out = (SkyCloudOut)0;
    djk_out.clip_position = sky_box_clip(d);
    djk_out.uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), float3(0.0));
    
    
    djk_out.color = sky_cloud_stage_color(float4(1.0));
    return djk_out;
}


[shader("fragment")]
float4 fs_sky_cloud(SkyCloudOut input) : SV_Target0 {
let base = textureSample(base_texture, base_sampler, input.uv) * input.color;
    if ((material_alpha_rejects(base.a))) {
        discard;
    }
    return vanilla_sky_night_tone(base);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_rt(uint i : SV_VertexID) {
return sky_box_vertex(0u, i);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_bk(uint i : SV_VertexID) {
return sky_box_vertex(1u, i);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_lf(uint i : SV_VertexID) {
return sky_box_vertex(2u, i);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_ft(uint i : SV_VertexID) {
return sky_box_vertex(3u, i);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_up(uint i : SV_VertexID) {
return sky_box_vertex(4u, i);
}


[shader("vertex")]
SkyBoxOut vs_sky_box_dn(uint i : SV_VertexID) {
return sky_box_vertex(5u, i);
}


float4 outer_sky_identity_light(float4 color) {
let sky_flags = camera.render_flags.y;
    var compensated = color;
    if (((sky_flags & 131072u) != 0u)) {
        compensated = float4(jk2_fast_decode(jk2_fast_encode(color.rgb) * 0.5), color.a);
    } else if (((sky_flags & 262144u) != 0u)) {
        compensated = float4(color.rgb * 0.5, color.a);
    }
    return vanilla_sky_night_tone(compensated);
}


float2 sky_box_uv(float2 uv) {
return clamp(uv, float2(0.001), float2(0.999));
}


[shader("fragment")]
float4 fs_sky_box_rt(SkyBoxOut input) : SV_Target0 {
return outer_sky_identity_light(textureSample(sky_rt, sky_sampler, sky_box_uv(input.uv)));
}


[shader("fragment")]
float4 fs_sky_box_bk(SkyBoxOut input) : SV_Target0 {
return outer_sky_identity_light(textureSample(sky_bk, sky_sampler, sky_box_uv(input.uv)));
}


[shader("fragment")]
float4 fs_sky_box_lf(SkyBoxOut input) : SV_Target0 {
return outer_sky_identity_light(textureSample(sky_lf, sky_sampler, sky_box_uv(input.uv)));
}


[shader("fragment")]
float4 fs_sky_box_ft(SkyBoxOut input) : SV_Target0 {
return outer_sky_identity_light(textureSample(sky_ft, sky_sampler, sky_box_uv(input.uv)));
}


[shader("fragment")]
float4 fs_sky_box_up(SkyBoxOut input) : SV_Target0 {
return outer_sky_identity_light(textureSample(sky_up, sky_sampler, sky_box_uv(input.uv)));
}


[shader("fragment")]
float4 fs_sky_box_dn(SkyBoxOut input) : SV_Target0 {
return outer_sky_identity_light(textureSample(sky_dn, sky_sampler, sky_box_uv(input.uv)));
}
#include "djk_shared/simulation__foliage_noise_position_24eeabd9dec9.slang"
#include "djk_shared/materials__surface_material_id_240cf84f3f14.slang"


float3 ninja_snow_vertex_offset(float3 position, float3 normal) {
return float3(0.0);
}
#include "djk_shared/simulation__snowflow_uv_f22a6b55e35d.slang"
#include "djk_shared/simulation__snowflow_sample_d8f361beda5b.slang"
#include "djk_shared/helpers__star_nest_display_to_linear_608aedbc861f.slang"
