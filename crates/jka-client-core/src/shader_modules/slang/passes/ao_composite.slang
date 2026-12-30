// Multiplies half-resolution AO fields over the scene (r_aoHalfRes), blended by depth.
// Texel i of `receivers` and `occlusion` stands for full pixel 2i.
// DJK_SAMPLES (render_defined) is set only when the scene depth is multisampled.
#include "full_compat.slang"

#ifdef DJK_SAMPLES
[[vk::binding(0, 0)]] Texture2DMS<float> depth_tex : register(t0, space0);
#else
[[vk::binding(0, 0)]] Texture2D<float> depth_tex : register(t0, space0);
#endif
[[vk::binding(1, 0)]] Texture2D<uint2> receivers : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> occlusion : register(t2, space0);

[shader("vertex")]
float4 vs_main(uint i : SV_VulkanVertexID) : SV_Position {
    return float4(float2(float((i << 1u) & 2u), float(i & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}

// The nearest sample, as ao_receiver.slang takes it.
float depth_at(int2 pixel) {
#ifdef DJK_SAMPLES
    var d = 0.0;
    for (var i = 0u; i < DJK_SAMPLES; i++) { d = max(d, depth_tex.Load(pixel, int(i))); }
    return d;
#else
    return depth_tex.Load(int3(pixel, 0));
#endif
}

[shader("fragment")]
float4 fs_main(float4 pos : SV_Position) : SV_Target0 {
    let pixel = int2(pos.xy);
    let base = pixel >> 1;
    var width = 0u;
    var height = 0u;
    receivers.GetDimensions(width, height);
    let last = int2(int(width), int(height)) - int2(1);
    let part = float2(pixel & 1) * 0.5;
    var ao : float[4];
    var share : float[4];
    var least = 1.0;
    for (var i = 0; i < 4; i++) {
        let offset = int2(i & 1, i >> 1);
        share[i] = (offset.x == 1 ? part.x : 1.0 - part.x) * (offset.y == 1 ? part.y : 1.0 - part.y);
        ao[i] = share[i] > 0.0 ? occlusion.Load(int3(min(base + offset, last), 0)).r : 1.0;
        least = min(least, ao[i]);
    }
    // Most pixels: no field reaches them.
    if (least >= 1.0) { discard; }
    let depth = depth_at(pixel);
    if (depth <= 0.0) { discard; }
    var sum = 0.0;
    var total = 0.0;
    for (var i = 0; i < 4; i++) {
        if (share[i] <= 0.0) { continue; }
        let other = asfloat(receivers.Load(int3(min(base + int2(i & 1, i >> 1), last), 0)).x);
        if (other <= 0.0) { continue; }
        // Reversed depth is close to 1 / distance, so this is the relative difference in distance.
        let weight = share[i] / (0.002 + abs(other - depth) / depth);
        sum += ao[i] * weight;
        total += weight;
    }
    if (total <= 0.0) { discard; }
    return float4(float3(clamp(sum / total, 0.0, 1.0)), 1.0);
}
