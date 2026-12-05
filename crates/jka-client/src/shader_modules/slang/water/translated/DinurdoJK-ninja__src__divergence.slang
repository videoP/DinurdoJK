// WP04 translated source fragment: DinurdoJK-ninja/src/divergence.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.

struct Params {
    float2 grid_cell_size;
    float2 sim_speed_coefficient;
    float2 world_offset_delta;
    float brush_puncture;
    float divergence_mult;
    uint crude_pressure_solver;
    uint _padding0;
    uint _padding1;
    uint _padding2;
};[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> advection_previous : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState grid_sampler : register(s2, space0);
[[vk::binding(3, 0)]] [vk::image_format(WP_NINJA_IMAGE_FORMAT)] RWTexture2D<float4> destination : register(u3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> pressure_previous : register(t4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> painter_previous : register(t5, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void divergence(uint3 id : SV_DispatchThreadID) {
    let size = wp_dims(destination);
    if (any(id.xy >= size)) { return; }
    let uv = ninja_unit(id.xy, size);
    
    
    let texel_step = params.grid_cell_size * params.sim_speed_coefficient;
    let du = float2(texel_step.x, 0.0);
    let dv = float2(0.0, texel_step.y);
    let right = wp_sample_level(advection_previous, grid_sampler, uv + du, 0.0).x;
    let left = wp_sample_level(advection_previous, grid_sampler, uv - du, 0.0).x;
    let up = wp_sample_level(advection_previous, grid_sampler, uv + dv, 0.0).y;
    let down = wp_sample_level(advection_previous, grid_sampler, uv - dv, 0.0).y;
    let div = (right - left) + (up - down); 
    
    let painter_index = ninja_unit_to_index(uv, wp_dims(painter_previous));
    let paint = wp_load(painter_previous, painter_index, 0).z;
    let mult = select(params.crude_pressure_solver != 0u, min(0.5, params.divergence_mult), params.divergence_mult);
    let g = clamp((paint * (params.brush_puncture * 0.01) + div) * mult, -2.0, 2.0);
    
    
    let r = wp_sample_level(pressure_previous, grid_sampler, uv + params.world_offset_delta, 0.0).x;
    wp_store(destination, int2(id.xy), float4(r, g, 0.0, 0.0));
}


