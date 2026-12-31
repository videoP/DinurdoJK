// Ponlai streaks, splash crowns and depth-tested distant rain.
#include "djk_shared/rain_particle.slang"
static const float WEATHER_PI = 3.14159265359;
struct CameraUniform {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;

};

struct RainRenderUniform {
    float4 color;
    float4 look;       // acid tint, underwater, early vertex rejection, impact opacity
    float4 splash_light; // direction toward sun, strength
    float4 ponlai; // amount, pixel angle, units per metre, reserved
    float4 veil;   // direction toward incoming drops, time
    float4 grid;   // light grid on, its scale, encoded light values, weather light sky color (rgb8, 0 = off)
    float4 sky[8]; // the relit sky as models take it (lighting/model_sky_light.slang); [6].w 0 = not relit

};

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera;
[[vk::binding(0, 1)]] StructuredBuffer<RainParticle> particles;
[[vk::binding(1, 1)]] ConstantBuffer<RainRenderUniform> rain;
[[vk::binding(2, 1)]] StructuredBuffer<uint> visible;
// The map's light grid (upload_static_light_grid): six light directions per cell, and which cells are lit.
struct LightVolume {
    float4 from_world[4]; // columns
    float4 falloff_intensity;
    float4 enabled;
};
[[vk::binding(3, 1)]] Texture3D<float4> light_volume;
[[vk::binding(4, 1)]] Texture3D<float4> light_cells;
[[vk::binding(5, 1)]] SamplerState light_sampler;
[[vk::binding(6, 1)]] ConstantBuffer<LightVolume> light_volume_info;

struct DropOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float across : TEXCOORD0;
    [[vk::location(1)]] float along : TEXCOORD1;
    [[vk::location(2)]] float opacity : TEXCOORD2;
    [[vk::location(3)]] float3 radiance : TEXCOORD3;
    [[vk::location(4)]] float3 veil_light : TEXCOORD4;

};

struct SplashOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] float age : TEXCOORD1;
    [[vk::location(2)]] float2 field : TEXCOORD2;    // tilt, size in pixels
    [[vk::location(3)]] float2 effect : TEXCOORD3;   // seed, energy
    [[vk::location(4)]] float3 incident : TEXCOORD4;
};

#define RELIT_SKY rain.sky
#include "djk_shared/relit_light_volume.slang"
#include "djk_shared/ponlai_rain.slang"

[shader("vertex")]
DropOut vs_drop(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    if (vertex_index >= 4u) return ponlaiVeilVertex(vertex_index - 4u, instance_index);
    let particle = particles[visible[instance_index]];
    if (rain.look.y > 0.5 || rain.look.z > 0.5) {
        let clip = mul(camera.view_proj, float4(particle.position_state.xyz, 1.0));
        if (rain.look.y > 0.5 || clip.w <= 0.01 || any(abs(clip.xy) > clip.w * 1.35)) {
            DropOut hidden = (DropOut)0;
            hidden.position = float4(2.5, 2.5, 0.0, 1.0);
            return hidden;
        }
    }
    return ponlaiStreak(particle, vertex_index);
}

[shader("fragment")]
float4 fs_drop(DropOut input) : SV_Target0 {
    if (input.opacity < 0.0) return ponlaiVeil(input);
    let profile = (1.0 - input.across * input.across) * smoothstep(0.0, 0.2, input.along)
        * smoothstep(0.0, 0.06, 1.0 - input.along);
    return float4(input.radiance, saturate(input.opacity * profile));
}

[shader("vertex")]
SplashOut vs_splash(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    let index = visible[RAIN_IMPACT_BASE + instance_index];
    float2 corners[6] = {
        float2(-1.0, -1.0), float2(1.0, -1.0), float2(-1.0, 1.0),
        float2(-1.0, 1.0), float2(1.0, -1.0), float2(1.0, 1.0)
    };
    return ponlaiImpact(particles[index], corners[vertex_index]);
}

[shader("fragment")]
float4 fs_splash(SplashOut input) : SV_Target0 {
    float4 impact = ponlaiSplash(input);
    impact.a *= rain.look.w;
    return impact;
}
