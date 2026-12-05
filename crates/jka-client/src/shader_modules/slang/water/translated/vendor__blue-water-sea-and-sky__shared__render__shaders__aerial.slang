// WP04 translated source fragment: vendor/blue-water-sea-and-sky/shared/render/shaders/aerial.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




[[vk::binding(6, 0)]] Texture3D<float4> aerial_volume : register(t6, space0);
[[vk::binding(7, 0)]] SamplerState aerial_sampler : register(s7, space0);


AerialSample aerial_at(float3 world) {
    let clip = world_to_clip(world);
    let ndc = clip.xy / max(clip.w, 1e-6);
    let uv = float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    return aerial_sample(aerial_volume, aerial_sampler, uv, distance(world, camera.position));
}


float3 aerial_apply(float3 color, float3 world) {
    let air = aerial_at(world);
    return color * air.transmittance + air.inscatter;
}



float3 aerial_apply_additive(float3 color, float3 world) {
    return color * aerial_at(world).transmittance;
}


