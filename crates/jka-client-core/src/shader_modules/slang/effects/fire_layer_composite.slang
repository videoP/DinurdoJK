// DJK_ROW_MAJOR
#include "full_compat.slang"
struct Vertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};
Vertex djk_make_Vertex(float4 v_position, float2 v_uv) { Vertex r = (Vertex)0; r.position = v_position; r.uv = v_uv; return r; }
[[vk::binding(0, 0)]] Texture2D<float4> source_image : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> coarser_bloom : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState bilinear : register(s2, space0);
[shader("vertex")]
Vertex fullscreen(uint index : SV_VulkanVertexID) {
let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    return djk_make_Vertex(float4(2.0 * uv.x - 1.0, 1.0 - 2.0 * uv.y, 0.0, 1.0), uv);
}
[shader("fragment")]
float4 composite(Vertex input) : SV_Target0 {
let fire = textureLoad(source_image, int2(input.position.xy), 0);
                    let bloom = textureSampleLevel(coarser_bloom, bilinear, input.uv, 0.0).rgb;
                    let color = fire.rgb + bloom;
                    if ((fire.a == 0.0 && all(color == float3(0.0)))) { discard; }
                    return float4(ninja_demo_film(color), fire.a);
}
[shader("fragment")]
float4 composite_resampled(Vertex input) : SV_Target0 {
let fire = textureSampleLevel(source_image, bilinear, input.uv, 0.0);
                    let bloom = textureSampleLevel(coarser_bloom, bilinear, input.uv, 0.0).rgb;
                    let color = fire.rgb + bloom;
                    if ((fire.a == 0.0 && all(color == float3(0.0)))) { discard; }
                    return float4(ninja_demo_film(color), fire.a);
}
// DJK_NINJA_DEMO_FILM
