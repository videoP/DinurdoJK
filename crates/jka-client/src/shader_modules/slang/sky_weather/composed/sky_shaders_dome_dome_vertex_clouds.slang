// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.dome.wgsl.dome_vertex
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


struct DomeVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 view_ray : TEXCOORD0;
};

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
    row_major float4x4 inverse_projection;
    row_major float4x4 view_to_world;
    float4 viewport;
    float3 wind_offset;
    float flash;
    float3 lightning_position;
    float lightning_intensity;
    float4 haze;
    float4 discs;
};

[[vk::binding(0, 1)]] ConstantBuffer<SkyUniforms> sky;

float3 corner_ray(float2 clip) {
    let djk_point = mul(float4(clip, 0.5, 1.0), sky.inverse_projection);
    return (mul(float4(djk_point.xyz / djk_point.w, 0.0), sky.view_to_world)).xyz;
}

[shader("vertex")]
DomeVertex dome_vertex(uint index : SV_VertexID) {

    let clip = float2(select(index == 1u, 3.0, -1.0), select(index == 2u, 3.0, -1.0));
    DomeVertex djk_out = {};
    djk_out.position = float4(clip, 0.0, 1.0);
    djk_out.view_ray = corner_ray(clip);
    return djk_out;
}
