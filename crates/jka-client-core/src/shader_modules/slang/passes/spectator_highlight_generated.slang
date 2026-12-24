// spectator_highlight. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct FullscreenOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

[[vk::binding(0, 0)]] Texture2D<float4> player_mask : register(t0, space0);

[[vk::binding(1, 0)]] SamplerState player_mask_sampler : register(s1, space0);

float4 stronger(float4 a, float4 b);


[shader("vertex")]
FullscreenOut vs_fullscreen(uint vertex_index : SV_VulkanVertexID) {
float2 positions[3] = {
        float2(-1.0, -3.0),
        float2(-1.0, 1.0),
        float2(3.0, 1.0)};
    let p = positions[vertex_index];
    FullscreenOut output = (FullscreenOut)0;
    output.position = float4(p, 0.0, 1.0);
    output.uv = float2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return output;
}


float4 stronger(float4 a, float4 b) {
if ((b.a > a.a)) {
        return b;
    }
    return a;
}


[shader("fragment")]
float4 fs_outline(FullscreenOut input) : SV_Target0 {
let center = textureSample(player_mask, player_mask_sampler, input.uv);
    if ((center.a > 0.02)) {
        discard;
    }

    let dims_u = textureDimensions(player_mask);
    let dims = float2(float(dims_u.x), float(dims_u.y));
    let texel = 1.0 / max(dims, float2(1.0));
    
    
    let r = 1.65;
    var best = textureSample(player_mask, player_mask_sampler, input.uv + float2( r, 0.0) * texel);
    best = stronger(best, textureSample(player_mask, player_mask_sampler, input.uv + float2(-r, 0.0) * texel));
    best = stronger(best, textureSample(player_mask, player_mask_sampler, input.uv + float2(0.0,  r) * texel));
    best = stronger(best, textureSample(player_mask, player_mask_sampler, input.uv + float2(0.0, -r) * texel));

    if ((best.a <= 0.02)) {
        discard;
    }

    
    let color = best.rgb / max(best.a, 0.001);
    return float4(color, min(best.a * 1.20, 0.96));
}
