// WP04 translated source fragment: vendor/blue-water-sea-and-sky/sky/shaders/common.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



struct SkyUniforms {
    float3 sun_scale;
    float saturation;
    float3 moon_scale;
    float multiple;
    float3 phase_lobe;
    float sun_lift;
    float3 phase_core;
    float camera_height;
    float3 direct_scale;
    float camera_horizon_cosine;
    float3 diffuse_scale;
    float game_scale;
    float3 sun_direction;
    float sun_active;
    float3 sun_irradiance;
    float moon_active;
    float3 moon_direction;
    float moon_phase;
    float3 moon_irradiance;
    float time;
    float3 camera_position;
    float sun_elevation;
    float3 galactic_x;
    float night;
    float3 galactic_y;
    float star_horizon;
    float3 galactic_z;
    float star_limit;
    float3 moon_right;
    float star_gain;
    float3 moon_up;
    float milky_way;
    float3 moon_sun;
    float moon_lit;
    float3 moon_surface;
    float moon_opposition;
    float3 earthshine;
    float moon_glow;
    float3 forward;
    float pixel_angle;
    float3 light_direction;
    float bake_spread;
    float3 light_color;
    float bake_level;
    float4x4 inverse_projection;
    float4x4 view_to_world;
    float4 viewport;
    float3 wind_offset;
    float flash;
    float3 lightning_position;
    float lightning_intensity;
    float4 haze;
    float4 discs;
};[[vk::binding(0, 1)]] ConstantBuffer<SkyUniforms> sky : register(b0, space1);


[[vk::binding(1, 1)]] Texture2D<float4> transmittance_table : register(t1, space1);
[[vk::binding(2, 1)]] Texture3D<float4> scattering_table : register(t2, space1);
[[vk::binding(3, 1)]] Texture3D<float4> single_mie_table : register(t3, space1);
[[vk::binding(4, 1)]] Texture3D<float4> higher_order_table : register(t4, space1);
[[vk::binding(5, 1)]] Texture2D<float4> irradiance_table : register(t5, space1);
[[vk::binding(6, 1)]] SamplerState linear_clamp : register(s6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> star_grid : register(t7, space1);
[[vk::binding(8, 1)]] Texture2D<float4> star_ramp : register(t8, space1);
[[vk::binding(9, 1)]] Texture2D<float4> milky_way_map : register(t9, space1);
[[vk::binding(10, 1)]] SamplerState milky_way_sampler : register(s10, space1);

[[vk::binding(11, 1)]] ConstantBuffer<AtmosphereParameters> air : register(b11, space1);

static const float PI = 3.141592653589793;

float luminance(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}


