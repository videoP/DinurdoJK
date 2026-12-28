// Blowing smoke sprites of snow and sand weather: the "fog" particle cloud of
// TaystJK tr_WorldEffects.cpp (GPL-2.0), CWeatherParticleCloud::Render. The host
// moves the particles (renderer/snow_clouds/smoke.rs). Drawn over the finished
// scene, so walls hide them through the scene depth, which also softens the cut.

struct CloudView {
    column_major float4x4 view_proj;
    column_major float4x4 inv_view_proj;
    float4 camera; // xyz render position
};

struct Sprite {
    float4 at;    // xyz render position, w alpha
    float4 light; // lit colour, size multiplier
};

struct SmokeParams {
    float4 right;  // xyz half width along the camera axis, w steam curl phase
    float4 up;
    Sprite sprites[1000]; // as many as the draw has instances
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
    [[vk::location(4)]] float height_offset : TEXCOORD4;
};

[shader("vertex")]
SmokeOut smoke_vs(uint vertex_index : SV_VulkanVertexID, uint instance_index : SV_VulkanInstanceID) {
    float2 corners[6] = {
        float2(0.0, 0.0), float2(1.0, 0.0), float2(0.0, 1.0),
        float2(1.0, 0.0), float2(1.0, 1.0), float2(0.0, 1.0)};
    float2 corner = corners[vertex_index];
    float4 sprite = smoke.sprites[instance_index].at;
    SmokeOut o;
    float2 offset = (corner * 2.0 - 1.0) * smoke.sprites[instance_index].light.w;
    o.world = sprite.xyz + smoke.right.xyz * offset.x + smoke.up.xyz * offset.y;
    o.height_offset = o.world.y - sprite.y;
    o.position = sprite.w > 0.0 ? mul(view.view_proj, float4(o.world, 1.0)) : float4(0.0, 0.0, 0.0, 0.0);
    o.uv = corner;
    o.alpha = sprite.w;
    o.color = smoke.sprites[instance_index].light.rgb;
    return o;
}

// gfx/misc/steam uses GL_ONE GL_ONE. Zero alpha makes OVER additive.
// The puffs hang low over the lava: feather them before the depth test cuts them.
[shader("fragment")]
float4 jka_steam_fs(SmokeOut input) : SV_Target0 {
    float base = smoothstep(-14.0, 10.0, input.height_offset);
    return float4(smoke_texture.Sample(smoke_sampler, input.uv).rgb * input.color * (input.alpha * base), 0.0);
}

// The wisps rise from 18 to 34 units over the lava plane. Feather the lower part
// before the depth test cuts through it. World height keeps this taper
// upright at grazing angles and leaves overhead views symmetric.
[shader("fragment")]
float4 steam_fs(SmokeOut input) : SV_Target0 {
    // Two rising ripples bend the texture and its silhouette together.
    // World position offsets their phase across the pool. Keep the outer
    // border pinned so the warp never exposes the edge of the quad.
    float2 q = input.uv * 2.0 - 1.0;
    float2 phase = float2(dot(input.world.xz, float2(0.035, 0.021)) + 5.0 * q.y,
                          dot(input.world.xz, float2(-0.024, 0.043)) + 4.0 * q.x + 2.0 * q.y);
    float2 curl = sin(phase - smoke.right.w * float2(2.0, 3.0));
    q += float2(0.085, 0.12) * curl * (1.0 - q * q);
    float mask = smoke_texture.Sample(smoke_sampler, q * 0.5 + 0.5).r;
    float base = smoothstep(-18.0, 1.0, input.height_offset);
    float edge = 1.0 - smoothstep(0.52, 1.0, dot(q, q));
    float opacity = input.alpha * mask * (1.30 - 0.30 * mask) * base * edge;
    return float4(input.color * opacity, opacity);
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
