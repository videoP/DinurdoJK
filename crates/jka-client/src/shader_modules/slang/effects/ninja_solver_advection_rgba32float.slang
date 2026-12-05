// WP06: runtime-composed source candidate: ninja_solver_advection_rgba32float
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
float2 ninja_unit(uint2 index, uint2 dimensions) {
    return (float2(index) + float2(0.5)) / float2(dimensions);
}

int2 ninja_unit_to_index(float2 unit, uint2 dimensions) {
    return int2(round(unit * float2(dimensions) - float2(0.5)));
}

struct Params {
    float2 grid_cell_size;
    float2 sim_speed_coefficient;
    float velocity_feedback;
    uint sim_area_clamp;
    float2 wind_uv_per_tick;
    float4 crust_diffusion;
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> composite_previous : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState grid_sampler : register(s2, space0);
[[vk::image_format("rgba32f")]] [[vk::binding(3, 0)]] RWTexture2D<float4> destination : register(u3, space0);

float lava_crust(float raw_density) {
    let b = 1.0 - sqrt(clamp(raw_density, 0.0, 1.0));
    return smoothstep(0.82, 0.96, 1.0 - 0.5 * b * b);
}
float2 lava_diffusion_flux(float2 uv, float3 centre, float mask) {
    let sample_uv = djk_select(frac(uv), uv, params.sim_area_clamp != 0u);
    let neighbour = composite_previous.SampleLevel(grid_sampler, sample_uv, 0.0).xyz;
    
    let face = 0.5 * (mask + lava_crust(neighbour.z));
    return face * (neighbour.xy - centre.xy);
}

[shader("compute")]
[numthreads(8,8,1)]
void advection(uint3 id : SV_DispatchThreadID) {
    let size = djk_dimensions(destination);
    if ((any(id.xy >= size))) { return; }
    let uv = ninja_unit(id.xy, size);
    
    let velocity = composite_previous.SampleLevel(grid_sampler, uv, 0.0).xy;
    let texel_step = params.grid_cell_size * params.sim_speed_coefficient;
    var backtrace = uv - velocity * texel_step - params.wind_uv_per_tick;
    if ((params.sim_area_clamp == 0u)) { backtrace = frac(backtrace); }

    let centre = composite_previous.SampleLevel(grid_sampler, backtrace, 0.0).xyz;
    var advected = centre * params.velocity_feedback;

    if ((params.crust_diffusion.x > 0.0)) {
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
    destination[int2(id.xy)] = float4(advected, 0.0);
}
