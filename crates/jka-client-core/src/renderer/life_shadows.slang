// Fish and coral shadows over the finished opaque scene (life_shadows.rs), looked up with tw_fish_shadow.slang.
// Both maps: z = coverage * height of the bed under the caster.
struct Params {
    float4x4 inverse_view_projection;
    // FishShadowWindow; slope.z = its water plane (map units)
    float4 fish_at, fish_slope;
    float4 coral_at, coral_slope;
    float4 target;    // xy 2 / target size, w exponent of the factor
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
#ifdef DJK_MSAA_DEPTH
[[vk::binding(1, 0)]] DepthTexture2DMS scene_depth;
#else
[[vk::binding(1, 0)]] DepthTexture2D scene_depth;
#endif
[[vk::binding(2, 0)]] Texture2D<float4> fish_map;
[[vk::binding(3, 0)]] SamplerState smpLinearClamp;
[[vk::binding(4, 0)]] Texture2D<float4> coral_map;

[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    float2 uv = float2(float((index << 1) & 2), float(index & 2));
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

// Rooms under the bed stay lit: how much of a shadow is left at P, metres from the water plane.
float over_bed(Texture2D<float4> map, float4 at, float4 slope, float base, float3 P) {
    float3 casters = map.SampleLevel(smpLinearClamp, twFishShadowUv(at, slope, P), 4.0).xyz;
    float bed = casters.z / max(casters.x, 1e-4) - base;
    return 1.0 - smoothstep(1.5, 3.0, bed - (P.y - at.z));
}
float fish_shadow(float3 world) {
    float3 P = (world - float3(0.0, params.fish_slope.z, 0.0)) / 40.0;
    float shadow = P.y < 0.0 ? twFishShadow(fish_map, params.fish_at, params.fish_slope, P) : 0.0;
    return shadow > 0.0 ? shadow * over_bed(fish_map, params.fish_at, params.fish_slope, TW_FISH_SHADOW_BASE, P) : 0.0;
}
float coral_shadow(float3 world) {
    float3 P = (world - float3(0.0, params.coral_slope.z, 0.0)) / 40.0;
    // The corals are in this depth too, and in the map as their coarsest mesh (tw_receiver_host.slang `lifeShade`).
    float shadow = P.y < 0.0 ? twCoralShadow(coral_map, params.coral_at, params.coral_slope, P, 0.12) : 0.0;
    return shadow > 0.0 ? shadow * over_bed(coral_map, params.coral_at, params.coral_slope, TW_CORAL_SHADOW_BASE, P) : 0.0;
}

float4 shade(float2 position, float depth) {
    // Reversed depth: 0 is the sky.
    if (depth <= 0.0) { return float4(0.0, 0.0, 0.0, 0.0); }
    float2 ndc = position * params.target.xy * float2(1.0, -1.0) + float2(-1.0, 1.0);
    float4 h = mul(float4(ndc, depth, 1.0), params.inverse_view_projection);
    float3 world = h.xyz / h.w;
    float shadow = 1.0 - (1.0 - saturate(fish_shadow(world))) * (1.0 - saturate(coral_shadow(world)));
    if (shadow <= 0.0) { return float4(0.0, 0.0, 0.0, 0.0); }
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
