// Blowing smoke sprites of snow and sand weather: the "fog" particle cloud of
// TaystJK tr_WorldEffects.cpp (GPL-2.0), CWeatherParticleCloud::Render. The host
// moves the particles (renderer/snow_clouds/smoke.rs). Drawn over the finished
// scene, so walls hide them through the scene depth, which also softens the cut.

struct CloudView {
    column_major float4x4 view_proj;
    column_major float4x4 inv_view_proj;
    float4 camera; // xyz render position
};

struct SmokeParams {
    float4 right;  // half width along the turned camera axes, map units
    float4 up;
    float4 sprites[60]; // xyz render position, w alpha
    float4 lights[60];  // lit colour
};

[[vk::binding(0, 0)]] ConstantBuffer<CloudView> view;
#ifdef DJK_MSAA
[[vk::binding(1, 0)]] Texture2DMS<float> scene_depth;
#else
[[vk::binding(1, 0)]] Texture2D<float> scene_depth;
#endif
[[vk::binding(2, 0)]] ConstantBuffer<SmokeParams> smoke;
[[vk::binding(3, 0)]] Texture2D<float4> smoke_texture;
[[vk::binding(4, 0)]] SamplerState smoke_sampler;

// Fade against walls, and near the eye (map units).
static const float SMOKE_SOFT = 48.0;
static const float SMOKE_NEAR = 24.0;
static const float SMOKE_NEAR_FULL = 140.0;

struct SmokeOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
    [[vk::location(2)]] float alpha : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float3 color : TEXCOORD3;
};

[shader("vertex")]
SmokeOut smoke_vs(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    float2 corners[6] = {
        float2(0.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0),
        float2(1.0, 0.0), float2(1.0, 1.0), float2(0.0, 1.0)};
    float2 corner = corners[vertex_index];
    float4 sprite = smoke.sprites[instance_index];
    SmokeOut o;
    o.world = sprite.xyz + smoke.right.xyz * (corner.x * 2.0 - 1.0) + smoke.up.xyz * (corner.y * 2.0 - 1.0);
    o.position = sprite.w > 0.0 ? mul(view.view_proj, float4(o.world, 1.0)) : float4(0.0, 0.0, 0.0, 0.0);
    o.uv = corner;
    o.alpha = sprite.w;
    o.color = smoke.lights[instance_index].rgb;
    return o;
}

// Nearest of the samples (reversed depth).
float device_depth(int2 pixel) {
#ifdef DJK_MSAA
    uint width, height, samples;
    scene_depth.GetDimensions(width, height, samples);
    float nearest = 0.0;
    for (uint i = 0u; i < samples; i++) { nearest = max(nearest, scene_depth.Load(pixel, int(i))); }
    return nearest;
#else
    return scene_depth.Load(int3(pixel, 0));
#endif
}

uint2 depth_size() {
    uint width, height;
#ifdef DJK_MSAA
    uint samples;
    scene_depth.GetDimensions(width, height, samples);
#else
    scene_depth.GetDimensions(width, height);
#endif
    return uint2(width, height);
}

// Distance from the eye to the scene behind a point.
float scene_distance(float3 world) {
    float4 clip = mul(view.view_proj, float4(world, 1.0));
    float2 ndc = clip.xy / clip.w;
    int2 size = int2(depth_size());
    int2 pixel = clamp(int2(float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * float2(size)), int2(0, 0), size - 1);
    float depth = device_depth(pixel);
    if (depth <= 0.0) { return 1.0e7; }
    float4 hit = mul(view.inv_view_proj, float4(ndc, depth, 1.0));
    return hit.w > 0.0 ? distance(hit.xyz / hit.w, view.camera.xyz) : 1.0e7;
}

[shader("fragment")]
float4 smoke_fs(SmokeOut input) : SV_Target0 {
    float eye = distance(input.world, view.camera.xyz);
    float room = scene_distance(input.world) - eye;
    if (room <= 0.0) { discard; }
    float opacity = smoke_texture.Sample(smoke_sampler, input.uv).r * input.alpha
        * saturate(room / SMOKE_SOFT) * smoothstep(SMOKE_NEAR, SMOKE_NEAR_FULL, eye);
    return float4(input.color * opacity, opacity);
}
