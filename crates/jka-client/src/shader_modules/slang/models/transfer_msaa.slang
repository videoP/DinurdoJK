// WP02 standalone source candidate; derived from live WGSL and composed helpers.
// See RESULTS.md for origin, ABI and unverified backend status.
[[vk::binding(0, 0)]] Texture2DMS<float4> image : register(t0, space0);

#ifndef DJK_LEGACY_ENCODED_BLEND
#define DJK_LEGACY_ENCODED_BLEND false
#endif
static const bool LEGACY_ENCODED_BLEND = DJK_LEGACY_ENCODED_BLEND;

[shader("vertex")]
float4 vertex(uint i : SV_VulkanVertexID) : SV_Position {
    float2 p[3] = {float2(-1.0,-1.0), float2(3.0,-1.0), float2(-1.0,3.0)};
    return float4(p[i],0.0,1.0);
}

[shader("fragment")]
float4 encode(float4 p : SV_Position, uint sample_ : SV_SampleIndex) : SV_Target0 {
    let c = image.Load(int2(p.xy), int(sample_));
    return float4(legacy_effect_encode(c.rgb),c.a);
}

[shader("fragment")]
float4 decode(float4 p : SV_Position, uint sample_ : SV_SampleIndex) : SV_Target0 {
    let c = image.Load(int2(p.xy), int(sample_));
    return float4(legacy_effect_decode(c.rgb),c.a);
}

float3 legacy_effect_encode(float3 color) {
    let c = max(color, float3(0.0));
    return select(c <= float3(0.0031308), c * 12.92, 1.055 * pow(c, float3(1.0/2.4)) - 0.055);
}

float3 legacy_effect_decode(float3 color) {
    let c = max(color, float3(0.0));
    return select(c <= float3(0.04045), c/12.92, pow((c + 0.055)/1.055, float3(2.4)));
}
