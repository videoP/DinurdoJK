#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VertexID) {return fullscreen(index);}
#include "color.slang"
[[vk::binding(0, 0)]] Texture2D<float4> source_texture : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> authored_texture : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState source_sampler : register(s2, space0);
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

[shader("fragment")] float4 fs_extract_modern(FullscreenOut input) : SV_Target0 {
    float3 modern = modern_extract(input.uv);
    // Alpha carries the modern red-highlight signal independently through the
    // shared pyramid so film halation remains luminance-driven in every Glow mode.
    return float4(modern, modern.r);
}

[shader("fragment")] float4 fs_extract_authored(FullscreenOut input) : SV_Target0 {
    // Halation disabled: avoid paying for modern scene extraction in authored-only mode.
    return float4(authored_downsample(input.uv), 0.0);
}

[shader("fragment")] float4 fs_extract_authored_halation(FullscreenOut input) : SV_Target0 {
    float3 modern = modern_extract(input.uv);
    return float4(authored_downsample(input.uv), modern.r);
}

[shader("fragment")] float4 fs_extract_combined(FullscreenOut input) : SV_Target0 {
    // Avoid a 2x hotspot when the same bright authored stage also crosses the
    // modern luminance threshold. Preserve the stronger RGB contribution.
    float3 modern = modern_extract(input.uv);
    float3 jka = authored_downsample(input.uv);
    return float4(max(modern, jka), modern.r);
}

[shader("fragment")] float4 fs_downsample(FullscreenOut input) : SV_Target0 {
    // Downsample all four channels: RGB is the selected Glow source, while A
    // remains the independent modern-highlight channel used only by halation.
    return tent_downsample(input.uv);
}
