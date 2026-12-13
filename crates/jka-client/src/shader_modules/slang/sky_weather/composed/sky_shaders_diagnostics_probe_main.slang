// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.diagnostics.wgsl.probe_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }

[[vk::binding(1, 2)]] StructuredBuffer<float4> probe_directions;
uint djk_count_probe_directions() { uint count,stride; probe_directions.GetDimensions(count,stride); return count; }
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

static const float HORIZON_EDGE = 0.0047;
#include "djk_shared/atmosphere__transmittance_to_space_bb64906ae031.slang"

struct SunSky {
    float3 sun;
    float3 skylight;
};
SunSky make_SunSky(float3 a0, float3 a1) { SunSky result; result.sun = a0; result.skylight = a1; return result; }

struct SunAndSky {
    float3 sun;
    float3 skylight;
};
SunAndSky make_SunAndSky(float3 a0, float3 a1) { SunAndSky result; result.sun = a0; result.skylight = a1; return result; }

static const int IRRADIANCE_TEXTURE_WIDTH = 64;

static const int IRRADIANCE_TEXTURE_HEIGHT = 16;
#include "djk_shared/lighting__get_irradiance_texture_uv_from_r_mu_s_99cff127482c.slang"
#include "djk_shared/atmosphere__get_transmittance_to_sun_b7cbd7245988.slang"
#include "djk_shared/lighting__get_sun_and_sky_scalar_irradiance_413399c3f72e.slang"

[[vk::binding(5, 1)]] Texture2D<float4> irradiance_table;

static const float naval_sky_common_PI = 3.141592653589793;
#include "djk_shared/lighting__sun_sky_scalar_irradiance_cdf44508b4ba.slang"
#include "djk_shared/lighting__get_sun_and_sky_irradiance_82dfd03f94d1.slang"

SunSky sun_sky_irradiance(float3 point_km, float3 normal) {
    let s = get_sun_and_sky_irradiance(
        air, transmittance_table, irradiance_table, linear_clamp, point_km, normal, sky.sun_direction);
    let up = dot(normal, normalize(point_km)) * 0.5 + 0.5;
    return make_SunSky(s.sun * sky.direct_scale, s.skylight * sky.diffuse_scale + GRADE_FLOOR * sky.haze.z * (naval_sky_common_PI * up));
}

[[vk::binding(2, 2)]] RWStructuredBuffer<float4> probe_radiance;

[shader("compute")]
[numthreads(64, 1, 1)]
void probe_main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= djk_count_probe_directions()) {
        return;
    }
    let probe = probe_directions[id.x];
    let direction = normalize(probe.xyz);
    float3 value = {};
    switch (uint(probe.w + 0.5)) {
        case 0u: {
            value = sky_radiance(direction, false);
         break; }
        case 1u: {
            value = sky_radiance(direction, true);
         break; }
        case 2u: {
            value = transmittance_to_space(direction, true);
         break; }
        case 3u: {
            value = transmittance_to_space(direction, false);
         break; }
        case 4u: {
            value = sun_sky_scalar_irradiance(probe.xyz).sun;
         break; }
        case 5u: {
            value = sun_sky_scalar_irradiance(probe.xyz).skylight;
         break; }
        case 7u: {
            value = sun_sky_irradiance(probe.xyz, float3(0.0, 1.0, 0.0)).sun;
         break; }
        case 8u: {
            value = sun_sky_irradiance(probe.xyz, float3(0.0, 1.0, 0.0)).skylight;
         break; }
        default: {

            value = get_transmittance_to_top_atmosphere_boundary(air, transmittance_table, probe.x, probe.y);
         break; }
    }
    probe_radiance[id.x] = float4(value, 1.0);
}
