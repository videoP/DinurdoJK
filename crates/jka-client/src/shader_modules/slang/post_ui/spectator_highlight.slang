#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_fullscreen(uint index : SV_VertexID) {return fullscreen(index);}
[[vk::binding(0, 0)]] Texture2D<float4> player_mask : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState player_mask_sampler : register(s1, space0);
float4 stronger(float4 a, float4 b) {
    if (b.a > a.a) {
        return b;
    }
    return a;
}

[shader("fragment")] float4 fs_outline(FullscreenOut input) : SV_Target0 {
    // The preceding visibility-erase pass leaves only player fragments hidden
    // by the final scene depth. Never tint that silhouette itself; expand it
    // outward into a narrow halo.
    float4 center = player_mask.Sample(player_mask_sampler, input.uv);
    if (center.a > 0.02) {
        discard;
    }

    uint2 dims_u = dimensions(player_mask);
    float2 dims = float2(float(dims_u.x), float(dims_u.y));
    float2 texel = 1.0 / max(dims, float2(1.0));
    // Four bilinear cardinal taps are enough for a soft ~2 px edge and keep
    // this fullscreen pass cheap enough for live spectator use.
    float r = 1.65;
    float4 best = player_mask.Sample(player_mask_sampler, input.uv + float2( r, 0.0) * texel);
    best = stronger(best, player_mask.Sample(player_mask_sampler, input.uv + float2(-r, 0.0) * texel));
    best = stronger(best, player_mask.Sample(player_mask_sampler, input.uv + float2(0.0,  r) * texel));
    best = stronger(best, player_mask.Sample(player_mask_sampler, input.uv + float2(0.0, -r) * texel));

    if (best.a <= 0.02) {
        discard;
    }

    // Linear filtering makes edge RGB effectively premultiplied by alpha.
    float3 color = best.rgb / max(best.a, 0.001);
    return float4(color, min(best.a * 1.20, 0.96));
}
