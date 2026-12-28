// Fish shadows over the finished opaque scene (decal.rs), looked up with tw_fish_shadow.slang.
// map z = coverage * height of the bed under the caster.
struct Params {
    float4x4 inverse_view_projection;
    float4 at, slope; // FishShadowWindow
    float4 target;    // xy 2 / target size, z water plane (map units), w exponent of the factor
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
#ifdef DJK_MSAA_DEPTH
[[vk::binding(1, 0)]] DepthTexture2DMS scene_depth;
#else
[[vk::binding(1, 0)]] DepthTexture2D scene_depth;
#endif
[[vk::binding(2, 0)]] Texture2D<float4> shadow_map;
[[vk::binding(3, 0)]] SamplerState smpLinearClamp;

[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    float2 uv = float2(float((index << 1) & 2), float(index & 2));
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

float4 shade(float2 position, float depth) {
    // Reversed depth: 0 is the sky.
    if (depth <= 0.0) { return float4(0.0, 0.0, 0.0, 0.0); }
    float2 ndc = position * params.target.xy * float2(1.0, -1.0) + float2(-1.0, 1.0);
    float4 h = mul(float4(ndc, depth, 1.0), params.inverse_view_projection);
    float3 P = (h.xyz / h.w - float3(0.0, params.target.z, 0.0)) / 40.0;
    if (P.y >= 0.0) { return float4(0.0, 0.0, 0.0, 0.0); }
    float shadow = twFishShadow(shadow_map, params.at, params.slope, P);
    if (shadow <= 0.0) { return float4(0.0, 0.0, 0.0, 0.0); }
    // Rooms under the bed stay lit.
    float3 casters = shadow_map.SampleLevel(smpLinearClamp, twFishShadowUv(params.at, params.slope, P), 4.0).xyz;
    float bed = casters.z / max(casters.x, 1e-4) - TW_FISH_SHADOW_BASE;
    shadow *= 1.0 - smoothstep(1.5, 3.0, bed - (P.y - params.at.z));
    return float4(0.0, 0.0, 0.0, 1.0 - pow(1.0 - saturate(shadow), params.target.w));
}

#ifdef DJK_MSAA_DEPTH
[shader("fragment")]
float4 fs_main(float4 clip : SV_Position, uint sample_index : SV_SampleIndex) : SV_Target0 {
    return shade(clip.xy, scene_depth.Load(int2(clip.xy), int(sample_index)));
}
#else
[shader("fragment")]
float4 fs_main(float4 clip : SV_Position) : SV_Target0 {
    return shade(clip.xy, scene_depth.Load(int3(int2(clip.xy), 0)));
}
#endif
