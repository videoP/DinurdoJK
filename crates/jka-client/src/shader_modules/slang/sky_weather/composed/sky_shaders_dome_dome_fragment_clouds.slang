// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.dome.wgsl.dome_fragment
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
typedef float4 DjkArray_float4_14[14];
typedef float DjkArray_float_14[14];
typedef float4 DjkArray_float4_8[8];
#include "djk_shared/helpers__make_DjkArray_float4_14_fd664091b7e2.slang"
#include "djk_shared/helpers__djk_dimensions_65d0cf2daef2.slang"
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
#include "djk_shared/helpers__djk_dimensions_227fbbb808fd.slang"
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }

struct DomeVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 view_ray : TEXCOORD0;
};
#include "djk_shared/simulation__CloudUniforms_1d9b6cdf12b9.slang"

[[vk::binding(0, 2)]] ConstantBuffer<CloudUniforms> clouds;

[[vk::binding(9, 2)]] Texture2D<float4> shadow_length_a;

[[vk::binding(10, 2)]] Texture2D<float4> shadow_length_b;

float clouds_shadow_length(float2 pixel) {
    if (clouds.state.z < 0.5 || clouds.shafts.w < 0.5) {
        return 0.0;
    }
    let size = djk_dimensions(shadow_length_a);
    let at = min(uint2(max(pixel / clouds.viewport.xy * float2(size), float2(0.0))), size - 1u);
    if (clouds.state.w > 0.5) {
        return djk_load(shadow_length_b, at, 0).r;
    }
    return djk_load(shadow_length_a, at, 0).r;
}

static const uint AERIAL_COLUMNS = 32u;

static const uint AERIAL_ROWS = 32u;

[[vk::binding(12, 1)]] StructuredBuffer<uint2> aerial_texels;
#include "djk_shared/helpers__half_value_dbded5eb9200.slang"

static const float AERIAL_SLICES = 32.0;
#include "djk_shared/atmosphere__aerial_over_sky_d0d6f67e2631.slang"
#include "djk_shared/interface__DensityProfileLayer_d7b1c3602195.slang"

[[vk::binding(11, 1)]] ConstantBuffer<AtmosphereParameters> air;
#include "djk_shared/interface__SkyUniforms_b50fcbce01fb.slang"

[[vk::binding(0, 1)]] ConstantBuffer<SkyUniforms> sky;

static const float SEA_HEIGHT = 0.002;

float3 camera_km() {
    return float3(0.0, air.bottom_radius + max(sky.camera_height, SEA_HEIGHT), 0.0);
}

float3 sea_km() {
    return float3(0.0, air.bottom_radius + SEA_HEIGHT, 0.0);
}
#include "djk_shared/helpers__horizon_cosine_0debd69ca110.slang"

static const float HORIZON_HOLD = 0.002;
#include "djk_shared/helpers__held_2b374d017538.slang"

float luminance(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

static const float GRADE_KNEE = 0.45;

static const float GRADE_CEILING = 0.95;
#include "djk_shared/helpers__shoulder_99624d4dddaf.slang"
#include "djk_shared/interface__Scattered_7868513c00b3.slang"

float safe_sqrt(float a) {
    return sqrt(max(a, 0.0));
}
#include "djk_shared/helpers__ray_intersects_ground_58b66f3a5065.slang"

float clamp_distance(float d) {
    return max(d, 0.0);
}
#include "djk_shared/atmosphere__distance_to_top_atmosphere_boundary_0505d8530bcd.slang"

static const int TRANSMITTANCE_TEXTURE_WIDTH = 256;

static const int TRANSMITTANCE_TEXTURE_HEIGHT = 64;
#include "djk_shared/atmosphere__get_transmittance_texture_uv_from_r_mu_537d495c4e34.slang"
#include "djk_shared/interface__Combined_9d523e9c5f61.slang"

static const int SCATTERING_TEXTURE_R_SIZE = 32;

static const int SCATTERING_TEXTURE_MU_SIZE = 128;

static const int SCATTERING_TEXTURE_MU_S_SIZE = 32;
#include "djk_shared/materials__get_scattering_texture_uvwz_from_r_mu_mu_s_nu_baf05f0f368e.slang"

static const int SCATTERING_TEXTURE_NU_SIZE = 8;
#include "djk_shared/helpers__get_combined_scattering_cac380a6911f.slang"

float clamp_cosine(float mu) {
    return clamp(mu, -1.0, 1.0);
}
#include "djk_shared/atmosphere__get_transmittance_720980207714.slang"
#include "djk_shared/lighting__get_sky_radiance_8a294a514fc2.slang"

[[vk::binding(1, 1)]] Texture2D<float4> transmittance_table;

[[vk::binding(2, 1)]] Texture3D<float4> scattering_table;

[[vk::binding(3, 1)]] Texture3D<float4> single_mie_table;

[[vk::binding(4, 1)]] Texture3D<float4> higher_order_table;

[[vk::binding(6, 1)]] SamplerState linear_clamp;

static const float3 SUN_TINT = float3(0.8544714731, 0.9810456685, 1.0178296435);

static const float naval_sky_bruneton_PI = 3.14159265358979323846;
#include "djk_shared/helpers__rayleigh_phase_function_ec571d7ee847.slang"
#include "djk_shared/helpers__aerosol_phase_8f3e206e85c6.slang"
#include "djk_shared/helpers__scattered_along_75bd2a93de12.slang"

static const float3 GRADE_FLOOR = float3(0.006, 0.0105, 0.02);

static const float GRADE_FLOOR_HORIZON = 0.5;
#include "djk_shared/helpers__night_floor_091a3e0e1c96.slang"
#include "djk_shared/helpers__dome_sky_1c7caa7a5bf9.slang"

static const float HORIZON_EDGE = 0.0047;
#include "djk_shared/atmosphere__transmittance_to_space_bb64906ae031.slang"
#include "djk_shared/screen__pixel_along_375ed882c63a.slang"

static const float DISC_RADIUS = 0.01224744871391589;

static const float CORONA_WIDTH = 0.003490658503988659;

static const float3 SUN_LIMB = float3(0.5, 0.6, 0.72);

static const float EDGE_PX = 0.8;

static const float CORONA = 0.045;

static const float SUN_DISC = 1.35;
#include "djk_shared/helpers__moon_cover_62e6f757a94a.slang"

static const float MOON_HALO_WIDTH = 0.0020943951023931952;

float mx_fade(float t) {
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}
#include "djk_shared/helpers__mx_bilerp_a2736ccd1c96.slang"

float mx_negate_if(float value, bool b) {
    return select(b, -value, value);
}
#include "djk_shared/helpers__mx_gradient_float2_95c6753f7df9.slang"
#include "djk_shared/helpers__mx_rotl32_d132cd7bc036.slang"
#include "djk_shared/helpers__mx_hash_int2_64cfb894b943.slang"

static const uint MARIA_COUNT = 14u;
#include "djk_shared/helpers__make_DjkArray_float4_14_ec84a344f35f.slang"
#include "djk_shared/helpers__mx_trilerp_e4ead8a8fdd5.slang"
#include "djk_shared/helpers__moon_rays_402cc7718b27.slang"
#include "djk_shared/helpers__to_galactic_802ea87b6f08.slang"

static const float STAR_CELLS = 80.0;

static const float WARP_B = 0.08442;

static const float WARP_A = 0.31157;

float star_warp(float u) {
    let a = abs(u);
    return u * ((1.0 - a) * (a * WARP_B + WARP_A) + 1.0);
}

[[vk::binding(7, 1)]] Texture2D<float4> star_grid;

float star_warp_slope(float u) {
    let a = abs(u);
    return a * (2.0 * (WARP_B - WARP_A)) - a * a * (3.0 * WARP_B) + (1.0 + WARP_A);
}

static const float STAR_MARGIN = 0.003316125578789226;

static const float STAR_FLUX_EXPONENT = 0.7308241808752198;

static const float STAR_PEAK = 1.0;

static const float SPREAD_PX = 0.8;

static const float BRIGHT_SPREAD = 0.3;

static const float STAR_MORE = 10.0;

static const float STAR_MORE_FROM = 5.0;

static const float naval_sky_common_PI = 3.141592653589793;

static const float TWINKLE_ZENITH = 0.1;

static const float TWINKLE_HORIZON = 0.6;

static const float COLOR_INDEX_LOW = -0.3;

static const float COLOR_INDEX_HIGH = 2.0;

[[vk::binding(8, 1)]] Texture2D<float4> star_ramp;

static const float2 COLOR_FADE = float2(1.5, 5.5);
#include "djk_shared/helpers__star_of_43bf45a067e4.slang"

static const int STAR_LAYERS = 4;

static const int STAR_LAYER_ROWS = 324;
#include "djk_shared/interface__star_in_cell_f2dce23b063b.slang"

[[vk::binding(9, 1)]] Texture2D<float4> milky_way_map;

[[vk::binding(10, 1)]] SamplerState milky_way_sampler;

static const float MILKY_WAY_ENCODING = 2.0;
#include "djk_shared/helpers__milky_way_047994d7efdf.slang"

static const float3 NIGHT_GLOW = float3(0.75, 1.15, 1.9);
#include "djk_shared/lighting__celestial_radiance_74c945ed25e9.slang"

float3 dome_radiance(float3 direction, float shadow_length) {
    return dome_sky(direction, false, shadow_length) + transmittance_to_space(direction, false) * celestial_radiance(direction);
}

static const float FLASH_CORE = 60.0;

static const float RAYLEIGH_HEIGHT_M = 8000.0;

static const float MIE_HEIGHT_M = 1200.0;

static const float3 FLASH_TINT = float3(0.8, 0.87, 1.0);
#include "djk_shared/lighting__flash_airlight_3468e88967b4.slang"

[shader("fragment")]
float4 dome_fragment(DomeVertex djk_in) : SV_Target0 {
    let direction = normalize(djk_in.view_ray);
    var shadow_length = 0.0;
    shadow_length = clouds_shadow_length(djk_in.position.xy);

    var radiance = aerial_over_sky(dome_radiance(direction, shadow_length), djk_in.position.xy * sky.viewport.zw);

    if (sky.lightning_intensity > 0.0) {
        radiance += flash_airlight(direction);
    }
    return float4(radiance, 1.0);
}
