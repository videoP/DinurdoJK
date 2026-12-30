// The surfaces AO fields fall on: each pixel's camera depth and geometric normal, found once
// from the scene depth and read by every field over it.
// DJK_SAMPLES (render_defined) is set only when the scene depth is multisampled.
// DJK_WRITE_DEPTH (render_defined) also keeps the resolved depth, for a target that cannot test the scene's.
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/ao_frame.slang"

#ifdef DJK_SAMPLES
[[vk::binding(1, 0)]] Texture2DMS<float> depth_tex : register(t1, space0);
#else
[[vk::binding(1, 0)]] Texture2D<float> depth_tex : register(t1, space0);
#endif

[shader("vertex")]
float4 vs_main(uint i : SV_VulkanVertexID) : SV_Position {
    return float4(float2(float((i << 1u) & 2u), float(i & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}

float depth_at(int2 pixel) {
    let q = clamp(pixel, int2(0), int2(frame.size.xy) - int2(1));
#ifdef DJK_SAMPLES
    var d = 0.0;
    for (var i = 0u; i < DJK_SAMPLES; i++) { d = max(d, depth_tex.Load(q, int(i))); }
    return d;
#else
    return depth_tex.Load(int3(q, 0));
#endif
}

// Toward the neighbour whose depth is closer, so that a normal does not bend over a silhouette.
float3 gradient(int2 pixel, int2 delta, float d, float3 world) {
    let a = depth_at(pixel - delta);
    let b = depth_at(pixel + delta);
    if (a > 0.0 && (b <= 0.0 || abs(a - d) < abs(b - d))) { return world - world_at(pixel - delta, a); }
    if (b > 0.0) { return world_at(pixel + delta, b) - world; }
    return float3(0.0);
}

struct ReceiverOut {
    uint2 receiver : SV_Target0;
#ifdef DJK_WRITE_DEPTH
    float depth : SV_Depth;
#endif
};

[shader("fragment")]
ReceiverOut fs_main(float4 pos : SV_Position) {
    let pixel = int2(pos.xy) * DJK_STEP;
    let d = depth_at(pixel);
    var result = (ReceiverOut)0;
#ifdef DJK_WRITE_DEPTH
    result.depth = d;
#endif
    if (d <= 0.0) { return result; }
    let world = world_at(pixel, d);
    let normal = cross(gradient(pixel, int2(0, 1), d, world), gradient(pixel, int2(1, 0), d, world));
    // Zero depth marks a pixel without a usable surface.
    if (dot(normal, normal) < 1e-14) { return result; }
    result.receiver = uint2(asuint(d), pack_normal(normalize(normal)));
    return result;
}
