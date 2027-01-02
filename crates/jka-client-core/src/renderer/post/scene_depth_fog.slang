// Fullscreen fog read from the depth the world pass already wrote: BSP global
// fog (brushNum -1), with the curves of post.slang legacy_global_fog_amount, or
// r_fogStrength's added fog. Blended over the scene as mix(scene, color, alpha).
// Sky vertices sit on the far plane (depth 0): no fog.

struct Params {
    float4 inverse_w_row; // last row of inverse(view_proj)
    float4 color_depth;   // rgb in the target's blend domain, w depthForOpaque
    float4 curve;         // x strength scale, y 0 table, 1 GL_EXP2 (r_drawfog 2), 2 added; zw 2 / size
};

[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
#ifdef DJK_MSAA_DEPTH
[[vk::binding(1, 0)]] DepthTexture2DMS scene_depth;
#else
[[vk::binding(1, 0)]] DepthTexture2D scene_depth;
#endif

[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    float2 uv = float2(float((index << 1) & 2), float(index & 2));
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

// R_FogImage: 256 texels, alpha = tr.fogTable (sqrt), 8 bits, linear filter.
float fog_texel_alpha(float texel_x) {
    float x = clamp(texel_x, 0.0, 255.0);
    float table_index = floor(clamp(x / 32.0, 0.0, 1.0) * 255.0);
    return floor(sqrt(table_index / 255.0) * 255.0) / 255.0;
}

float4 fog(float2 position, float depth) {
    if (depth <= 0.0) { return float4(params.color_depth.rgb, 0.0); }
    float2 ndc = position * params.curve.zw * float2(1.0, -1.0) + float2(-1.0, 1.0);
    // inverse(view_proj) * (ndc, depth, 1) = world / clip.w, so its w is 1 / forward distance.
    float forward = 1.0 / max(dot(params.inverse_w_row, float4(ndc, depth, 1.0)), 1e-9);
    float normalized = forward / params.color_depth.w * params.curve.x;
    float alpha;
    if (params.curve.y > 1.5) {
        alpha = clamp(1.0 - exp(-normalized * 0.26), 0.0, 1.0);
    } else if (params.curve.y > 0.5) {
        alpha = clamp(1.0 - exp(-5.5412635 * normalized * normalized), 0.0, 1.0);
    } else {
        float texel = normalized * 32.0;
        float base = floor(texel);
        alpha = lerp(fog_texel_alpha(base), fog_texel_alpha(base + 1.0), texel - base);
    }
    return float4(params.color_depth.rgb, alpha);
}

#ifdef DJK_MSAA_DEPTH
[shader("fragment")]
float4 fs_main(float4 clip : SV_Position, uint sample_index : SV_SampleIndex) : SV_Target0 {
    return fog(clip.xy, scene_depth.Load(int2(clip.xy), int(sample_index)));
}
#else
[shader("fragment")]
float4 fs_main(float4 clip : SV_Position) : SV_Target0 {
    return fog(clip.xy, scene_depth.Load(int3(int2(clip.xy), 0)));
}
#endif
