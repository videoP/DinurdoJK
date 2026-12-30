// The color of the sea about a waterspout's foot, as it stands in the picture before the tornado is laid over it: the
// mean of some points on the water, those that nothing hides. Blended over many frames into one texel, premultiplied.
struct Params { float4 points[16]; };   // xy pixel, z the depth from which something hides it, w 1 in the picture
[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
#ifdef DJK_MSAA_DEPTH
[[vk::binding(1, 0)]] Texture2DMS<float4> scene;
[[vk::binding(2, 0)]] DepthTexture2DMS scene_depth;
#else
[[vk::binding(1, 0)]] Texture2D<float4> scene;
[[vk::binding(2, 0)]] DepthTexture2D scene_depth;
#endif

[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    float2 uv = float2(float((index << 1) & 2), float(index & 2));
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}
[shader("fragment")]
float4 fs_main(float4 clip : SV_Position) : SV_Target0 {
    float4 sum = float4(0.0);
    for (int i = 0; i < 16; i++) {
        float4 at = params.points[i];
        if (at.w < 0.5) { continue; }
#ifdef DJK_MSAA_DEPTH
        if (scene_depth.Load(int2(at.xy), 0) > at.z) { continue; }
        sum += float4(clamp(scene.Load(int2(at.xy), 0).rgb, 0.0, 8.0), 1.0);
#else
        if (scene_depth.Load(int3(int2(at.xy), 0)) > at.z) { continue; }
        sum += float4(clamp(scene.Load(int3(int2(at.xy), 0)).rgb, 0.0, 8.0), 1.0);
#endif
    }
    if (sum.w < 0.5) { discard; }
    return float4(sum.rgb / sum.w, 1.0) * 0.06;
}
