// Fire Smoke Gaussian bloom
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Filter {
    float4 axis_tint;
    float4 taps[32];
};

struct Vertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

Vertex djk_make_Vertex(float4 v_position, float2 v_uv) { Vertex r = (Vertex)0; r.position = v_position; r.uv = v_uv; return r; }

[[vk::binding(0, 0)]] Texture2D<float4> source_image : register(t0, space0);

[[vk::binding(1, 0)]] Texture2D<float4> coarser_bloom : register(t1, space0);

[[vk::binding(2, 0)]] SamplerState bilinear : register(s2, space0);

[[vk::binding(3, 0)]] ConstantBuffer<Filter> blur_uniform : register(b3, space0);

float3 read_source(float2 uv);


[shader("vertex")]
Vertex fullscreen(uint index : SV_VulkanVertexID) {
let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    return djk_make_Vertex(float4(2.0 * uv.x - 1.0, 1.0 - 2.0 * uv.y, 0.0, 1.0), uv);
}


float3 read_source(float2 uv) {
return textureSampleLevel(source_image, bilinear, uv, 0.0).rgb;
}


[shader("fragment")]
float4 half_res(Vertex input) : SV_Target0 {
return float4(read_source(input.uv), 0.0);
}


[shader("fragment")]
float4 extract(Vertex input) : SV_Target0 {
let color = read_source(input.uv);
    let luma = dot(float3(0.2126, 0.7152, 0.0722), color);
    return float4(color * clamp((luma - 1.0) * 0.5, 0.0, 1.0), 0.0);
}


[shader("fragment")]
float4 downsample(Vertex input) : SV_Target0 {
let texel = 1.0 / float2(textureDimensions(source_image));
    let a = read_source(input.uv - texel);
    let b = read_source(input.uv + texel);
    let c = read_source(input.uv + float2(texel.x, -texel.y));
    let d = read_source(input.uv + float2(-texel.x, texel.y));
    return float4(max((a + b + c + d) * 0.25, float3(0.0)), 0.0);
}


[shader("fragment")]
float4 gaussian(Vertex input) : SV_Target0 {
var sum = float3(0.0);
    for (var index = 0u; index < 32u; index++) {
        let tap = blur_uniform.taps[index].xy;
        if ((tap.y <= 0.0)) { break; }
        sum += read_source(input.uv + tap.x * blur_uniform.axis_tint.xy) * tap.y;
    }
    if ((blur_uniform.axis_tint.w != 0.0)) {
        sum += textureSampleLevel(coarser_bloom, bilinear, input.uv, 0.0).rgb;
    }
    return float4(sum, 0.0);
}
