// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.bsp.wgsl.fs_sky
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_8[8];
#include "djk_shared/interface__VertexOut_e607c263ee08.slang"

#ifndef DJK_ENABLE_DYNAMIC_LIGHT_DEBUG
#define DJK_ENABLE_DYNAMIC_LIGHT_DEBUG true
#endif
static const bool ENABLE_DYNAMIC_LIGHT_DEBUG = DJK_ENABLE_DYNAMIC_LIGHT_DEBUG;
#include "djk_shared/lighting__LightingSettings_ab4bcbf679da.slang"

[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings;

bool dynamic_light_debug_enabled() {

    return (lighting_settings.feature_flags.z & 0x100u) != 0u;
}
#include "djk_shared/interface__Camera_eb1dd4ff6efe.slang"

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera;

bool ocean_connected_sky_below_horizon(float direction_z) {
    return (camera.render_flags.y & 65536u) != 0u && direction_z < 0.0;
}

#ifndef DJK_MATERIAL_KEY_TC_GEN
#define DJK_MATERIAL_KEY_TC_GEN 4294967295u
#endif
static const uint MATERIAL_KEY_TC_GEN = DJK_MATERIAL_KEY_TC_GEN;
#include "djk_shared/materials__Material_620f86f64d48.slang"

[[vk::binding(4, 1)]] ConstantBuffer<Material> material;
#include "djk_shared/materials__material_tc_gen_1a64ba2e52ef.slang"
static const uint MATERIAL_KEY_FLAGS_W_MASK = DJK_MATERIAL_KEY_FLAGS_W_MASK;

#ifndef DJK_MATERIAL_KEY_FLAGS_W
#define DJK_MATERIAL_KEY_FLAGS_W 0u
#endif
static const uint MATERIAL_KEY_FLAGS_W = DJK_MATERIAL_KEY_FLAGS_W;
#include "djk_shared/materials__material_flags_w_7e8001b37fed.slang"

static const uint MATERIAL_FLAG_SKYBOX = 0x00000001u;

#ifndef DJK_ENABLE_SKY_DEBUG
#define DJK_ENABLE_SKY_DEBUG true
#endif
static const bool ENABLE_SKY_DEBUG = DJK_ENABLE_SKY_DEBUG;

[[vk::binding(5, 1)]] Texture2D<float4> sky_rt;

[[vk::binding(11, 1)]] SamplerState sky_sampler;

[[vk::binding(9, 1)]] Texture2D<float4> sky_up;
#include "djk_shared/materials__sky_uv_17d080f1f86a.slang"
#include "djk_shared/screen__vanilla_sky_night_tone_02c14ed11a36.slang"
#include "djk_shared/lighting__outer_sky_identity_light_1eb3d5bfb723.slang"

[[vk::binding(7, 1)]] Texture2D<float4> sky_lf;

[[vk::binding(6, 1)]] Texture2D<float4> sky_bk;

[[vk::binding(8, 1)]] Texture2D<float4> sky_ft;

[[vk::binding(10, 1)]] Texture2D<float4> sky_dn;
#include "djk_shared/screen__sample_outer_sky_raw_a9b2a295ff5a.slang"
#include "djk_shared/helpers__star_nest_display_to_linear_8c34da865c9b.slang"
#include "djk_shared/materials__shader_stage_time_27f2f3f677f3.slang"
#include "djk_shared/simulation__sky_cloud_uv_1f0f2038e96e.slang"

[[vk::binding(0, 1)]] Texture2D<float4> base_texture;

[[vk::binding(1, 1)]] SamplerState base_sampler;

#ifndef DJK_MATERIAL_KEY_FLAGS_MASK
#define DJK_MATERIAL_KEY_FLAGS_MASK 0u
#endif
static const uint MATERIAL_KEY_FLAGS_MASK = DJK_MATERIAL_KEY_FLAGS_MASK;

#ifndef DJK_MATERIAL_KEY_FLAGS
#define DJK_MATERIAL_KEY_FLAGS 0u
#endif
static const uint MATERIAL_KEY_FLAGS = DJK_MATERIAL_KEY_FLAGS;
#include "djk_shared/materials__material_flags_603b55652790.slang"

static const uint MATERIAL_FLAG_RGB_VERTEX = 0x00000001u;

static const uint MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX = 0x00080000u;

static const uint MATERIAL_FLAG_ALPHA_VERTEX = 0x00100000u;

static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX = 0x00200000u;

static const uint MATERIAL_FLAG_RGB_WAVE = 0x08000000u;
#include "djk_shared/water__wave_noise_32528a71dd7e.slang"

static const uint MATERIAL_FLAG_ALPHA_WAVE = 0x10000000u;
#include "djk_shared/water__apply_wave_gens_6e379c1c813c.slang"
#include "djk_shared/simulation__sky_cloud_color_be429a3e905b.slang"

[shader("fragment")]
float4 fs_sky(VertexOut input) : SV_Target0 {
    if ((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        return float4(0.012, 0.012, 0.012, 1.0);
    }

    let raw_direction = float3(input.sky_dir_ao.x, -input.sky_dir_ao.z, input.sky_dir_ao.y);
    if (ocean_connected_sky_below_horizon(raw_direction.z)) {

        if (material_tc_gen() == 4u || (material_flags_w() & MATERIAL_FLAG_SKYBOX) == 0u) { discard; }
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    if (ENABLE_SKY_DEBUG) {
        let probe = (camera.render_flags.y >> 8u) & 3u;
        if (probe != 0u && material_tc_gen() != 4u && (material_flags_w() & MATERIAL_FLAG_SKYBOX) != 0u) {
            return sample_sky_cost_probe(raw_direction, probe);
        }
    }
    let d = normalize(raw_direction);

    if (ENABLE_SKY_DEBUG && (camera.render_flags.y & 2u) != 0u) {
        if (material_tc_gen() == 4u) { discard; }
        return experimental_star_nest_sky(d);
    }
    if (material_tc_gen() == 4u) {

        return sky_cloud_color(input, d);
    }
    if ((material_flags_w() & MATERIAL_FLAG_SKYBOX) == 0u) {

        discard;
    }

    return sample_outer_sky(d);
}
