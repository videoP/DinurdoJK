// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/backdrop.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



[[vk::binding(0, 1)]] Texture2D<float4> sky_atlas : register(t0, space1);
[[vk::binding(1, 1)]] SamplerState sky_sampler : register(s1, space1);
[[vk::binding(2, 1)]] ConstantBuffer<SkyEnvironment> sky_env : register(b2, space1);

struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 ndc : TEXCOORD0;
};[shader("vertex")]
VertexOut vertex(uint index : SV_VertexID) {
    let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    var wp_output: VertexOut = (VertexOut)0;
    wp_output.ndc = uv * 2.0 - 1.0;
    wp_output.clip = float4(wp_output.ndc, 0.0, 1.0);
    return wp_output;
}

[shader("fragment")]
[[vk::location(0)]] float4 fragment(VertexOut wp_input) : SV_Target0 {
    return float4(env_radiance(sky_atlas, sky_sampler, sky_env, view_ray(wp_input.ndc), 0.0), 1.0);
}


