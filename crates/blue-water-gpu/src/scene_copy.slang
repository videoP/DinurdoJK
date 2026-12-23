// Opaque scene color and reversed-Z depth into single-sampled targets (scene_copy.rs).
// The host puts `#define DJK_SAMPLES n` in front for a multisampled scene.
#ifdef DJK_SAMPLES
[[vk::binding(0, 0)]] Texture2DMS<float4> color_in;
[[vk::binding(1, 0)]] DepthTexture2DMS depth_in;
#else
[[vk::binding(0, 0)]] Texture2D<float4> color_in;
[[vk::binding(1, 0)]] DepthTexture2D depth_in;
#endif

struct Output {
    float4 color : SV_Target0;
    float depth : SV_Depth;
};

[shader("vertex")]
float4 vertex_main(uint id : SV_VertexID) : SV_Position {
    float2 xy = float2(float((id << 1) & 2), float(id & 2));
    return float4(xy * 2.0 - 1.0, 0.0, 1.0);
}

// The nearest (largest reversed) depth, and which sample holds it.
float nearest_depth(int2 p, out int nearest_sample) {
    nearest_sample = 0;
#ifdef DJK_SAMPLES
    float nearest = 0.0;
    for (int i = 0; i < DJK_SAMPLES; i++) {
        float d = depth_in.Load(p, i);
        if (d > nearest) { nearest = d; nearest_sample = i; }
    }
    return nearest;
#else
    return depth_in.Load(int3(p, 0));
#endif
}

// At MSAA silhouettes the color comes from the nearest sample, so color and geometry stay paired.
[shader("fragment")]
Output fragment_main(float4 position : SV_Position) {
    int2 p = int2(position.xy);
    int nearest_sample;
    Output output;
    output.depth = nearest_depth(p, nearest_sample);
#ifdef DJK_SAMPLES
    output.color = color_in.Load(p, nearest_sample);
#else
    output.color = color_in.Load(int3(p, 0));
#endif
    return output;
}

[shader("fragment")]
float fragment_depth(float4 position : SV_Position) : SV_Depth {
    int nearest_sample;
    return nearest_depth(int2(position.xy), nearest_sample);
}
