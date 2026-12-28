// Same world-space impact normals as lake.slang's lake_wake. The shared
// rain pass writes signed normal XZ to BA. RG is reserved for actor wakes.
[[vk::binding(27, 1)]] Texture2DArray<float4> twRainAtlas;

float2 twRainNormal(float2 worldXZ) {
    let field = twDjkClip.rain;
    if (field.w < 0.0) return float2(0.0);
    let uv = (worldXZ - field.xy) * field.z;
    let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    if (edge <= 0.0) return float2(0.0);
    return twRainAtlas.SampleLevel(smpLinearClamp, float3(uv, field.w), 0.0).ba
        * smoothstep(0.0, 0.08, edge);
}
