// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.environment_bake.wgsl.bake_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
void djk_store(RWTexture2D<float4> tex, int2 coord, float4 val) { tex[coord] = val; }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }

static const uint SEA_SAMPLES = 64u;
typedef float4 DjkArray_float4_SEA_SAMPLES[SEA_SAMPLES];

groupshared DjkArray_float4_SEA_SAMPLES sea_light;

static const float naval_sky_common_PI = 3.141592653589793;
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

float3 sky_radiance(float3 direction, bool from_sea) {
    return dome_sky(direction, from_sea, 0.0);
}

float4 sea_light_sample(uint index) {
    let u = float2((float(index) + 0.5) / float(SEA_SAMPLES), float(reversebits(index)) * 2.3283064365386963e-10);
    let angle = 2.0 * naval_sky_common_PI * u.y;
    let across = float2(cos(angle), sin(angle));
    let sine = sqrt(u.x);
    let sky_light = sky_radiance(float3(across.x * sine, sqrt(1.0 - u.x), across.y * sine), true);
    var through = 1.0;
    return float4(sky_light, through);
}

struct BakeParams {
    uint face_size;
    uint first_row;
    uint last_row;
    float texel_angle;
};

[[vk::binding(1, 3)]] ConstantBuffer<BakeParams> bake;
#include "djk_shared/materials__cube_uv_direction_d7afb7253abb.slang"

static const float HORIZON_EDGE = 0.0047;
#include "djk_shared/atmosphere__transmittance_to_space_bb64906ae031.slang"

static const float DISC_RADIUS = 0.01224744871391589;
#include "djk_shared/helpers__moon_glow_81bed8ee15e3.slang"

[[vk::binding(9, 1)]] Texture2D<float4> milky_way_map;

[[vk::binding(10, 1)]] SamplerState milky_way_sampler;

static const float MILKY_WAY_ENCODING = 2.0;
#include "djk_shared/helpers__milky_way_ecad5cfd0fba.slang"

static const float3 NIGHT_GLOW = float3(0.75, 1.15, 1.9);
#include "djk_shared/lighting__celestial_diffuse_radiance_914c298f5f5a.slang"

static const float3 REC709 = float3(0.2126, 0.7152, 0.0722);

static const float WATER_F0 = 0.02;

float schlick(float cosine) {
    let grazing = 1.0 - clamp(cosine, 0.0, 1.0);
    let grazing2 = grazing * grazing;
    return WATER_F0 + grazing2 * grazing2 * grazing * (1.0 - WATER_F0);
}

static const float3 WATER_BODY = float3(0.003, 0.015, 0.035);

static const float SEA_SLOPE_VARIANCE = 0.039;
#include "djk_shared/helpers__smith_lambda_01c0d84df0b3.slang"

static const float GLITTER_HORIZON = 0.26;
#include "djk_shared/helpers__sea_fcde17ae297c.slang"

[shader("compute")]
[numthreads(8, 8, 1)]
void bake_main(uint3 id : SV_DispatchThreadID, uint index : SV_GroupIndex) {
    sea_light[index] = sea_light_sample(index);
    GroupMemoryBarrierWithGroupSync();
    let s = bake.face_size;
    let row = id.y + bake.first_row;
    if (id.x >= 3u * s || row >= min(2u * s, bake.last_row)) {
        return;
    }
    let face = float(id.x / s + 3u * (row / s));
    let local = float2(float(id.x % s), float(row % s));

    let uv = (local - 0.5) / float(s - 2u);
    let direction = normalize(cube_uv_direction(uv, face));
    float3 color = {};

    float clear = {};
    if (direction.y >= 0.0) {
        let sky_light = dome(direction);
        clear = dot(sky_light, REC709);
        color = sky_light;
    } else {
        var mean = float4(0.0);
        for (var i = 0u; i < SEA_SAMPLES; i++) {
            mean += sea_light[i];
        }
        mean /= float(SEA_SAMPLES);
        let sky_irradiance = mean.rgb * naval_sky_common_PI;
        color = sea(direction, sky_irradiance, mean.a);
        clear = dot(sea(direction, sky_irradiance, 1.0), REC709);
    }
    djk_store(atlas, uint2(id.x, row), float4(color, clear));
}
