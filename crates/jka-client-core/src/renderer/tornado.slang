// Lays the tornado's picture (tornado_march.slang) over the scene, behind what stands in front of it.
struct Params {
    float4x4 inverse_view_projection;
    float4 eye_world;   // xyz map units, w map units in one of the picture's metres
    float4 target;      // xy 2 / size of the scene, z depth samples, w opacity
    float4 picture;     // xy 1 / size of the picture, zw texels of it a pixel
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params;
#ifdef DJK_MSAA_DEPTH
[[vk::binding(1, 0)]] DepthTexture2DMS scene_depth;
#else
[[vk::binding(1, 0)]] DepthTexture2D scene_depth;
#endif
[[vk::binding(2, 0)]] Texture2D<float4> storm;
[[vk::binding(3, 0)]] Texture2D<float4> deck;
[[vk::binding(4, 0)]] Texture2D<float2> distances;
[[vk::binding(5, 0)]] SamplerState linear_clamp;

// Metres over which it fades where it meets the scene.
static const float SOFT = 9.0;

[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    float2 uv = float2(float((index << 1) & 2), float(index & 2));
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}
float load_depth(int2 position, int index) {
#ifdef DJK_MSAA_DEPTH
    return scene_depth.Load(position, index);
#else
    return scene_depth.Load(int3(position, 0));
#endif
}
float3 unproject(float2 position, float depth) {
    float2 ndc = position * params.target.xy * float2(1.0, -1.0) + float2(-1.0, 1.0);
    float4 h = mul(float4(ndc, depth, 1.0), params.inverse_view_projection);
    return h.xyz / h.w;
}

[shader("fragment")]
float4 fs_main(float4 clip : SV_Position) : SV_Target0 {
    // Four taps half a texel off average the 3 x 3 texels the march's jitter is spread over.
    float2 uv = clip.xy * params.picture.zw * params.picture.xy;
    float4 a = float4(0.0), b = float4(0.0);
    float2 sum = float2(0.0), weight = float2(1e-5);
    for (int i = 0; i < 4; i++) {
        float2 at = uv + (float2(float(i & 1), float(i >> 1)) - 0.5) * params.picture.xy;
        float4 s = storm.SampleLevel(linear_clamp, at, 0.0);
        float4 d = deck.SampleLevel(linear_clamp, at, 0.0);
        float2 t = distances.SampleLevel(linear_clamp, at, 0.0);
        a += s * 0.25;
        b += d * 0.25;
        sum += t * float2(s.a, d.a);
        weight += float2(s.a, d.a);
    }
    if (a.a + b.a < 0.002) { discard; }
    float2 t = sum / weight;

    int samples = max(int(params.target.z), 1);
    float2 open = float2(0.0);
    for (int i = 0; i < samples; i++) {
        float depth = load_depth(int2(clip.xy), i);
        float scene = depth > 0.0 ? distance(unproject(clip.xy, depth), params.eye_world.xyz) / params.eye_world.w : 1e9;
        open += smoothstep(-SOFT, SOFT, scene - t);
    }
    open *= params.target.w / float(samples);
    a *= open.x;
    b *= open.y;
    return float4(a.rgb + b.rgb * (1.0 - a.a), a.a + b.a * (1.0 - a.a));
}
