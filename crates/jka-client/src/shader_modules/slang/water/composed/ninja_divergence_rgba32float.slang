// WP04 source candidate, offline assembled before translation.
// Private provider source/precision composition
#include "../translated/wp04_compat.slang"













float2 ninja_unit(uint2 index, uint2 dimensions) {
    return (float2(index) + float2(0.5)) / float2(dimensions);
}

int2 ninja_unit_to_index(float2 unit, uint2 dimensions) {
    return int2(round(unit * float2(dimensions) - float2(0.5)));
}


float sat(float x) { return clamp(x, 0.0, 1.0); }
float ninja_edge(float2 uv, float width, float exponent, bool one_bit) {
    let k = 1.0 / max(width, 0.001);
    let p = abs(2.0 * k * uv - float2(k));
    let q = sat(k - 0.01 - max(p.x, p.y));
    if (one_bit) { return select(q < 1.0, 0.0, 1.0); }
    return pow(q, max(exponent, 0.01));
}
float4 ninja_translucent(float4 source, float4 dest, float exponent) {
    
    
    let k = select(exponent == 0.0, 1.0, pow(source.a, exponent));
    return float4(source.rgb * source.a + dest.rgb * (1.0 - k), max(source.a, dest.a));
}


float hlsl_clamp(float x, float lo, float hi) { return min(max(x, lo), hi); }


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
[[vk::binding(3, 0)]] [vk::image_format("rgba32f")] RWTexture2D<float4> destination : register(u3, space0);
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


