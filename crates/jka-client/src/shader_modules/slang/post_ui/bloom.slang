// DJK_NATIVE_DXIL_RECIPE bloom
#include "fullscreen.slang"
#ifdef DJK_NATIVE_DXIL
cbuffer DjkDrawConstants : DJK_SPECIAL_REGISTER { uint3 djk_draw_constants; };
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VertexID) {return fullscreen(index + djk_draw_constants.x);}
#else
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreen(index);}
#endif
#include "color.slang"
#ifdef DJK_NATIVE_DXIL
Texture2D<float4> source_texture : DJK_REG_0_0;
Texture2D<float4> authored_texture : DJK_REG_0_1;
// HAL's sampler index table is a real structured uint buffer, unlike ordinary
// wgpu storage buffers. Use the existing uniform descriptor heap index.
StructuredBuffer<uint> djk_sampler_indices : DJK_SAMPLER_INDICES_0;
SamplerState djk_sampler_heap[2048] : DJK_SAMPLER_HEAP;
#define source_sampler djk_sampler_heap[djk_sampler_indices[DJK_SAMPLER_SLOT_0_2]]
#else
[[vk::binding(0, 0)]] Texture2D<float4> source_texture : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> authored_texture : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState source_sampler : register(s2, space0);
#endif
float4 source(float2 uv) {
    return source_texture.Sample(source_sampler,
        clamp(uv, float2(0.0), float2(1.0))
    );
}

float3 authored(float2 uv) {
    return authored_texture.Sample(source_sampler,
        clamp(uv, float2(0.0), float2(1.0))
    ).rgb;
}

float4 tent_downsample(float2 uv) {
    uint2 dims_u = dimensions(source_texture);
    float2 texel = 1.0 / float2(float(dims_u.x), float(dims_u.y));
    // Much wider neutral veiling glare with the same five taps and same three
    // pyramid passes. Each lower-resolution stage compounds this footprint.
    float2 diagonal = texel * 4.25;
    float4 color = source(uv) * 0.25;
    color += source(uv + float2(-diagonal.x, -diagonal.y)) * 0.1875;
    color += source(uv + float2( diagonal.x, -diagonal.y)) * 0.1875;
    color += source(uv + float2(-diagonal.x,  diagonal.y)) * 0.1875;
    color += source(uv + float2( diagonal.x,  diagonal.y)) * 0.1875;
    return color;
}

float3 modern_extract(float2 uv) {
    float3 color = tent_downsample(uv).rgb;
    float bright = smoothstep(0.52, 0.86, luminance(color));
    return color * bright;
}

float3 authored_downsample(float2 uv) {
    uint2 dims_u = dimensions(authored_texture);
    float2 texel = 1.0 / float2(float(dims_u.x), float(dims_u.y));
    float2 diagonal = texel * 4.25;
    float3 color = authored(uv) * 0.25;
    color += authored(uv + float2(-diagonal.x, -diagonal.y)) * 0.1875;
    color += authored(uv + float2( diagonal.x, -diagonal.y)) * 0.1875;
    color += authored(uv + float2(-diagonal.x,  diagonal.y)) * 0.1875;
    color += authored(uv + float2( diagonal.x,  diagonal.y)) * 0.1875;
    return color;
}

struct BloomSettings { uint4 values; };
#ifdef DJK_NATIVE_DXIL
ConstantBuffer<BloomSettings> bloom_settings : DJK_REG_0_3;
#else
[[vk::binding(3, 0)]] ConstantBuffer<BloomSettings> bloom_settings : register(b3, space0);
#endif

[shader("fragment")] float4 fs_extract(FullscreenOut input) : SV_Target0 {
    uint mode = bloom_settings.values.x;
    // Authored-only draws can skip modern scene sampling altogether.
    if (mode == 1u) return float4(authored_downsample(input.uv), 0.0);

    float3 modern = modern_extract(input.uv);
    if (mode == 0u) return float4(modern, modern.r);

    float3 jka = authored_downsample(input.uv);
    // Alpha remains the independent modern highlight used for halation.
    if (mode == 2u) return float4(jka, modern.r);
    // Combined mode keeps the stronger contribution at each hotspot.
    return float4(max(modern, jka), modern.r);
}

[shader("fragment")] float4 fs_downsample(FullscreenOut input) : SV_Target0 {
    return tent_downsample(input.uv);
}
