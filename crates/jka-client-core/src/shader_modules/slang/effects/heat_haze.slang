// Heat haze passes around the shared vector buffer: nearest depth, saber
// blades as heat sources, and the warp of the scene.
#include "djk_shared/heat_refraction.slang"

#ifdef HEAT_DEPTH_MSAA
[[vk::binding(0, 0)]] Texture2DMS<float> device_depth : register(t0, space0);
#else
[[vk::binding(0, 0)]] Texture2D<float> device_depth : register(t0, space0);
#endif

[shader("vertex")]
float4 heat_fullscreen(uint i : SV_VulkanVertexID) : SV_Position {
    const float2 p[3] = { float2(-1.0, -1.0), float2(3.0, -1.0), float2(-1.0, 3.0) };
    return float4(p[i], 0.0, 1.0);
}

// Reversed depth: the nearest of the covered pixels has the largest value.
[shader("fragment")]
float4 heat_depth_fragment(float4 position : SV_Position) : SV_Target0 {
    uint w, h;
#ifdef HEAT_DEPTH_MSAA
    uint samples;
    device_depth.GetDimensions(w, h, samples);
#else
    device_depth.GetDimensions(w, h);
#endif
    let size = int2(w, h);
    let base = int2(position.xy) * 2;
    var nearest = 0.0;
    for (int i = 0; i < 4; i += 1) {
        let pixel = min(base + int2(i & 1, i >> 1), size - 1);
#ifdef HEAT_DEPTH_MSAA
        nearest = max(nearest, device_depth.Load(pixel, 0));
#else
        nearest = max(nearest, device_depth.Load(int3(pixel, 0)));
#endif
    }
    if (nearest <= 1e-7) { return float4(65000.0); }
    let uv = position.xy * heat.inv_size.xy;
    let world = mul(heat.inv_view_proj, float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, nearest, 1.0));
    return float4(min(distance(world.xyz / world.w, heat.eye_time.xyz), 65000.0));
}

struct HeatBladeIn {
    // Hilt end and lit length ratio, then tip and blade radius.
    [[vk::location(0)]] float4 base : TEXCOORD0;
    [[vk::location(1)]] float4 tip : TEXCOORD1;
};
struct HeatBladeOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 base : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 tip : TEXCOORD2;
};
// Reach of the hot air around a blade, in blade radii.
static const float BLADE_AIR = 5.5;

[shader("vertex")]
HeatBladeOut heat_blade_vertex(HeatBladeIn blade, uint i : SV_VulkanVertexID) {
    const float2 corners[6] = { float2(1.0, 1.0), float2(-1.0, 1.0), float2(1.0, -1.0),
        float2(1.0, -1.0), float2(-1.0, 1.0), float2(-1.0, -1.0) };
    let corner = corners[i];
    let a = blade.base.xyz;
    let b = blade.tip.xyz;
    let axis = normalize(b - a);
    let eye = heat.eye_time.xyz;
    let end = corner.y > 0.0 ? b : a;
    let view = normalize(eye - end);
    var across = cross(axis, eye - a);
    if (dot(across, across) < 1e-3) { across = cross(axis, abs(axis.y) > 0.9 ? float3(1.0, 0.0, 0.0) : float3(0.0, 1.0, 0.0)); }
    across = normalize(across);
    var cap = cross(view, across);
    if (dot(cap, axis) < 0.0) { cap = -cap; }
    let reach = blade.tip.w * BLADE_AIR;
    HeatBladeOut o;
    o.world = end + (across * corner.x + cap * corner.y) * reach;
    o.position = mul(heat.view_proj, float4(o.world, 1.0));
    o.base = blade.base;
    o.tip = blade.tip;
    return o;
}

[shader("fragment")]
float4 heat_blade_fragment(HeatBladeOut blade) : SV_Target0 {
    let eye = heat.eye_time.xyz;
    let ray = normalize(blade.world - eye);
    let a = blade.base.xyz;
    let ba = blade.tip.xyz - a;
    let oa = eye - a;
    let len2 = max(dot(ba, ba), 1e-4);
    let along = dot(ba, ray);
    var h = saturate((dot(ba, oa) - dot(ray, oa) * along) / max(len2 - along * along, 1e-3 * len2));
    let s = max(dot(a + ba * h - eye, ray), 0.0);
    let p = eye + ray * s;
    h = saturate(dot(p - a, ba) / len2);
    let v = p - (a + ba * h);
    let radius = blade.tip.w;
    // Hot air collects above the blade and thins out below it.
    let lift = v.y > 0.0 ? 0.42 : 1.5;
    let air = length(float3(v.x, v.y * lift, v.z)) / radius;
    let d = length(v) / radius;
    // The blade itself stays sharp: only the air outside its core bends light.
    let shell = smoothstep(0.35, 1.1, d);
    let edge = saturate(1.0 - d / BLADE_AIR);
    let weight = exp(-0.55 * air * air) * shell * smoothstep(0.0, 0.35, edge) * blade.base.w;
    if (weight < 0.002) { discard; }
    let cell = 1.9 * radius;
    let footprint = s * heat.inv_size.y / heat.up_focal.w;
    return heat_vector(p, heat_gradient(p, cell, 5.5, footprint), cell, weight, 1.5, blade.position.xy);
}

[[vk::binding(0, 1)]] Texture2D<float4> heat_vectors : register(t0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> heat_scene : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState heat_clamp : register(s2, space1);

[shader("fragment")]
float4 heat_apply_fragment(float4 position : SV_Position) : SV_Target0 {
    let uv = position.xy * heat.inv_size.zw;
    let gathered = heat_vectors.SampleLevel(heat_clamp, uv, 0.0);
    if (gathered.z < 1e-3) { discard; }
    var offset = gathered.xy;
    // Nothing is read from outside the frame.
    if (heat.control.y > 0.5) { return float4(abs(offset) * 120.0, 0.35 * gathered.z, 1.0); }
    let border = min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y));
    offset *= smoothstep(0.0, 0.02, border);
    // Unreal's soft threshold: the pull fades out as the source moves in front of the air.
    let air = gathered.w / gathered.z;
    let source = int2(clamp((uv + offset) / heat.inv_size.xy, float2(0.0), 1.0 / heat.inv_size.xy - 1.0));
    let behind = heat_depth.Load(int3(source, 0)).r;
    offset *= saturate((behind - air) / (0.03 * air + 2.0) + 1.0);
    // Turbulence is faster than a frame: average the bend over its short travel.
    let color = 0.28 * heat_scene.SampleLevel(heat_clamp, uv + 0.72 * offset, 0.0).rgb
        + 0.44 * heat_scene.SampleLevel(heat_clamp, uv + offset, 0.0).rgb
        + 0.28 * heat_scene.SampleLevel(heat_clamp, uv + 1.28 * offset, 0.0).rgb;
    return float4(color, 1.0);
}

// Puts the warped pixels back into the scene; heat_scene is the warped copy here.
[shader("fragment")]
float4 heat_resolve_fragment(float4 position : SV_Position) : SV_Target0 {
    if (heat_vectors.SampleLevel(heat_clamp, position.xy * heat.inv_size.zw, 0.0).z < 1e-3) { discard; }
    return heat_scene.Load(int3(int2(position.xy), 0));
}
