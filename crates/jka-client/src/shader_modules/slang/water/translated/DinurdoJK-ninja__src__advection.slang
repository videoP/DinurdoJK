// WP04 translated source fragment: DinurdoJK-ninja/src/advection.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.

struct Params {
    float2 grid_cell_size;
    float2 sim_speed_coefficient;
    float velocity_feedback;
    uint sim_area_clamp;
    float2 wind_uv_per_tick;
    float4 crust_diffusion;
};[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> composite_previous : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState grid_sampler : register(s2, space0);
[[vk::binding(3, 0)]] [vk::image_format(WP_NINJA_IMAGE_FORMAT)] RWTexture2D<float4> destination : register(u3, space0);



float lava_crust(float raw_density) {
    let b = 1.0 - sqrt(clamp(raw_density, 0.0, 1.0));
    return smoothstep(0.82, 0.96, 1.0 - 0.5 * b * b);
}
float2 lava_diffusion_flux(float2 uv, float3 centre, float mask) {
    let sample_uv = select(params.sim_area_clamp != 0u, uv, frac(uv));
    let neighbour = wp_sample_level(composite_previous, grid_sampler, sample_uv, 0.0).xyz;
    
    let face = 0.5 * (mask + lava_crust(neighbour.z));
    return face * (neighbour.xy - centre.xy);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void advection(uint3 id : SV_DispatchThreadID) {
    let size = wp_dims(destination);
    if (any(id.xy >= size)) { return; }
    let uv = ninja_unit(id.xy, size);
    
    let velocity = wp_sample_level(composite_previous, grid_sampler, uv, 0.0).xy;
    let texel_step = params.grid_cell_size * params.sim_speed_coefficient;
    var backtrace = uv - velocity * texel_step - params.wind_uv_per_tick;
    if (params.sim_area_clamp == 0u) { backtrace = frac(backtrace); }
    
    
    let centre = wp_sample_level(composite_previous, grid_sampler, backtrace, 0.0).xyz;
    var advected = centre * params.velocity_feedback;
    
    
    
    if (params.crust_diffusion.x > 0.0) {
        let mask = lava_crust(centre.z);
        let h = 1.0 / float2(size);
        let dx = float2(h.x, 0.0);
        let dy = float2(0.0, h.y);
        let flux = lava_diffusion_flux(backtrace + dx, centre, mask)
                 + lava_diffusion_flux(backtrace - dx, centre, mask)
                 + lava_diffusion_flux(backtrace + dy, centre, mask)
                 + lava_diffusion_flux(backtrace - dy, centre, mask);
        advected = float3(advected.xy + flux * (0.24 * params.crust_diffusion.x * params.velocity_feedback), advected.z);
    }
    wp_store(destination, int2(id.xy), float4(advected, 0.0));
}


