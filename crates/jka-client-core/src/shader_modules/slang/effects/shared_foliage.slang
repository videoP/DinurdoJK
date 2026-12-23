// WP06: runtime-composed source candidate: shared_foliage
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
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
static const uint MATERIAL_FLAG_PLANAR_ENVIRONMENT = 0x00002000u;
static const uint MATERIAL_FLAG_PLANAR_DEBUG = 0x00004000u;
static const uint MATERIAL_FLAG_BLENDED_ENVIRONMENT = 0x00008000u;
static const uint MATERIAL_FLAG_WATER_PRIMARY = 0x00010000u;
static const uint MATERIAL_FLAG_VERTEX_LIT = 0x00020000u;
static const uint MATERIAL_FLAG_RMO_SPECULAR_ALPHA = 0x00040000u;
static const uint MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX = 0x00080000u;
static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;
static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;
static const uint MATERIAL_FLAG_SSR = 0x00400000u;
static const uint MATERIAL_FLAG_EXPLICIT_LIGHTMAP = 0x00800000u;
static const uint MATERIAL_FLAG_HAS_LIGHTMAP = 0x01000000u;
static const uint MATERIAL_FLAG_OPAQUE_STAGE = 0x02000000u;
static const uint MATERIAL_FLAG_GLOBAL_FOG = 0x04000000u;
static const uint MATERIAL_FLAG_RGB_WAVE = 0x08000000u;
static const uint MATERIAL_FLAG_ALPHA_WAVE = 0x10000000u;
static const uint MATERIAL_FLAG_LEGACY_SRGB = 0x20000000u;
static const uint MATERIAL_FLAG_MASK_TEXTURE_ALPHA = 0x40000000u;
static const uint MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE = 0x80000000u;
static const uint MATERIAL_FLAG_SKYBOX = 0x00000001u;
static const uint MATERIAL_FLAG_DETAIL = 0x00000002u;
static const uint MATERIAL_FLAG_AUTHORED_ENVIRONMENT = 0x00000004u;
static const uint MATERIAL_FLAG_THERMAL_LAVA = 0x00000008u;
static const uint MATERIAL_FLAG_THERMAL_SURFACELIGHT = 0x00000020u;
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
static const uint MATERIAL_SURFACE_KIND_SHIFT = 8u;

[[vk::binding(1, 0)]] Texture2D<float4> foliage_wind_noise : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState foliage_wind_sampler : register(s2, space0);

float3 foliage_noise_position(float3 position, float4 wind, float variation) {
    let speed = length(wind.xy);
    if ((speed <= 0.00001)) { return position; }
    let direction = wind.xy / speed;
    let root_m = position.xz / 64.0;
    let advected = root_m - wind.zw;

    let broad = foliage_wind_noise.SampleLevel(foliage_wind_sampler, advected * 0.025, 0.0).r * 2.0 - 1.0;
    let detail_uv = advected * 0.075
        + float2(variation * 19.17, variation * 7.31)
        + position.y * float2(0.00017, 0.00011);
    let detail = foliage_wind_noise.SampleLevel(foliage_wind_sampler, detail_uv, 0.0).r * 2.0 - 1.0;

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

float3 foliage_model_position(float3 position, float tag, float4 wind) {
    if ((tag < 0.5)) { return position; }
    return foliage_noise_position(position, wind, max(tag - 1.0, 0.0));
}
