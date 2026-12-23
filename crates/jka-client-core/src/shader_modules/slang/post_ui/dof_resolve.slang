float3 dof_vertical_resolve(Texture2D<float4> gathered, SamplerState sampler, float2 uv,
    float3 color, float radius, float quality, float viewport_height) {
    // A dry river eye skips the horizontal draw, leaving zero alpha.
    float4 center = gathered.SampleLevel(sampler, uv, 0.0);
    if (center.a < 0.5) return color;

    // Adaptive uses the wider kernel only once the CoC would expose the tap spacing.
    bool high_quality = quality > 1.5 || (quality > 0.5 && radius >= 6.0);
    float2 texel = float2(0.0, 1.0 / max(viewport_height, 1.0));
    float3 blurred;
    if (high_quality) {
        float scale = radius / 7.30294072;
        float2 o1 = 1.45842952 * scale * texel;
        float2 o2 = 3.40398481 * scale * texel;
        float2 o3 = 5.35180578 * scale * texel;
        float2 o4 = 7.30294072 * scale * texel;
        blurred = center.rgb * 0.13357122;
        blurred += (gathered.SampleLevel(sampler, uv + o1, 0.0).rgb + gathered.SampleLevel(sampler, uv - o1, 0.0).rgb) * 0.23330843;
        blurred += (gathered.SampleLevel(sampler, uv + o2, 0.0).rgb + gathered.SampleLevel(sampler, uv - o2, 0.0).rgb) * 0.13592781;
        blurred += (gathered.SampleLevel(sampler, uv + o3, 0.0).rgb + gathered.SampleLevel(sampler, uv - o3, 0.0).rgb) * 0.05138318;
        blurred += (gathered.SampleLevel(sampler, uv + o4, 0.0).rgb + gathered.SampleLevel(sampler, uv - o4, 0.0).rgb) * 0.01259497;
    } else {
        float scale = radius / 3.23076923;
        float2 o1 = 1.38461538 * scale * texel;
        float2 o2 = 3.23076923 * scale * texel;
        blurred = center.rgb * 0.22702703;
        blurred += (gathered.SampleLevel(sampler, uv + o1, 0.0).rgb + gathered.SampleLevel(sampler, uv - o1, 0.0).rgb) * 0.31621622;
        blurred += (gathered.SampleLevel(sampler, uv + o2, 0.0).rgb + gathered.SampleLevel(sampler, uv - o2, 0.0).rgb) * 0.07027027;
    }
    return lerp(color, blurred, smoothstep(0.20, 1.25, radius));
}

// The emission fixture keeps the Gaussian resolve callable in the compositor.
#ifdef DJK_EMIT_DOF_RESOLVE
Texture2D<float4> resolve_input;
SamplerState resolve_sampler;
[shader("fragment")]
float4 emit_dof_resolve(float3 uv_radius : TEXCOORD0, float3 color : TEXCOORD1,
    float2 quality_height : TEXCOORD2) : SV_Target0 {
    return float4(dof_vertical_resolve(resolve_input, resolve_sampler, uv_radius.xy, color,
        uv_radius.z, quality_height.x, quality_height.y), 1.0);
}
#endif
