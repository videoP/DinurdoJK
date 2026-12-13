// WP04 source candidate, offline assembled before translation.
// Dependency-expanded declaration candidate; not exact live host composition
#include "../translated/wp04_compat.slang"
























struct wp_naval_ocean_sky_environment_SkyEnvironment {
    float2 texel_size;
    float max_mip;
    float generation;
    float3 light_direction;
    float light_intensity;
    float3 light_color;
    float night;
    float3 sun_direction;
    float moon_phase;
    float3 moon_direction;
    float moon_illumination;
};static const float wp_naval_ocean_sky_environment_PI = 3.141592653589793;


static const float wp_naval_ocean_sky_environment_CUBEUV_R0 = 1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_M0 = -2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R1 = 0.8;
static const float wp_naval_ocean_sky_environment_CUBEUV_M1 = -1.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R4 = 0.4;
static const float wp_naval_ocean_sky_environment_CUBEUV_M4 = 2.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R5 = 0.305;
static const float wp_naval_ocean_sky_environment_CUBEUV_M5 = 3.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_R6 = 0.21;
static const float wp_naval_ocean_sky_environment_CUBEUV_M6 = 4.0;
static const float wp_naval_ocean_sky_environment_CUBEUV_MIN_MIP_LEVEL = 4.0;
#include "djk_shared/water__wp_naval_ocean_sky_environment_CUBEUV_MIN_TILE_SIZE_f9d6fb2a706a.slang"
#include "djk_shared/interface__wp_naval_camera_Camera_ddf35229d8b9.slang"
#include "djk_shared/interface__wp_naval_camera_curved_257ac5ea1b96.slang"











[[vk::binding(0, 1)]] Texture2D<float4> sky_atlas : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState sky_sampler : register(s1, space1);
[[vk::binding(2, 1)]] ConstantBuffer<wp_naval_ocean_sky_environment_SkyEnvironment> sky_env : register(b2, space1);

struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 ndc : TEXCOORD0;
};[shader("vertex")]
VertexOut vertex(uint index : SV_VertexID) {
    let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    var wp_output: VertexOut = (VertexOut)0;
    wp_output.ndc = uv * 2.0 - 1.0;
    wp_output.clip = float4(wp_output.ndc, 0.0, 1.0);
    return wp_output;
}

[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input) : SV_Target0 {
    return float4(wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, wp_naval_camera_view_ray(wp_input.ndc), 0.0), 1.0);
}


