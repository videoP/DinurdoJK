// complexity_composite. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

static const float3 UNREAL_SHADER_COMPLEXITY_COLORS[9] = {
    float3(0.0,   1.0,   0.127),
    float3(0.0,   1.0,   0.0),
    float3(0.046, 0.52,  0.0),
    float3(0.215, 0.215, 0.0),
    float3(0.52,  0.046, 0.0),
    float3(0.7,   0.0,   0.0),
    float3(1.0,   0.0,   0.0),
    float3(1.0,   0.0,   0.5),
    float3(1.0,   0.9,   0.9),
};

[[vk::binding(0, 0)]] Texture2D<float4> cost_buffer : register(t0, space0);


[shader("vertex")]
float4 vs_composite(uint index : SV_VulkanVertexID) : SV_Position {
let x = float((index << 1u) & 2u);
    let y = float(index & 2u);
    return float4(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}


[shader("fragment")]
float4 fs_composite(float4 pos : SV_Position) : SV_Target0 {
let cost = textureLoad(cost_buffer, int2(pos.xy), 0).r;
    if ((cost <= 0.001)) { discard; }
    
    let segment = clamp(cost / 3.0, 0.0, 8.0);
    let i = min(uint(segment), 7u);
    let fraction = segment - float(i);
    let rgb = lerp(UNREAL_SHADER_COMPLEXITY_COLORS[i],
                  UNREAL_SHADER_COMPLEXITY_COLORS[i + 1u], fraction);
    
    
    return float4(rgb, 1.0);
}
