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
    uint sample_count;
    uint step_index;
    uint sim_area_clamp;
    uint edge_mask_enabled;
    float pressure_feedback;
    float divergence_feedback;
    float edge_width;
    float edge_pow;
    float4 weights[16];
};[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> pressure_previous : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState grid_sampler : register(s2, space0);
[[vk::binding(3, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> destination : register(u3, space0);



float edge_mask(float2 uv, float width, float exponent) {
    let inv_width = 1.0 / max(width, 0.001);
    let t = abs(inv_width * (uv * 2.0) - float2(inv_width));
    return pow(clamp((inv_width - 0.01) - max(t.x, t.y), 0.0, 1.0), max(exponent, 0.01));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void pressure(uint3 id : SV_DispatchThreadID) {
    let size = wp_dims(destination);
    if (any(id.xy >= size)) { return; }
    let uv = ninja_unit(id.xy, size);
    let count = params.sample_count;
    let step = params.grid_cell_size * params.sim_speed_coefficient;
    let vertical = params.step_index != 0u;
    let direction = select(vertical, float2(0.0, step.y), float2(step.x, 0.0));
    let offset_center = uv - direction * (float(count - 1u) / 2.0);
    let c = select(params.sim_area_clamp != 0u, 1.0, 0.0);
    var average = float2(0.0);
    
    
    for (var ix = 0u; ix <= count; ix += 1u) {
        let sample_uv = frac(min(max(offset_center + direction * (float2(float(ix)) - direction),
            float2(c - 1.0)), float2(2.0 - c)));
        let sampled = wp_sample_level(pressure_previous, grid_sampler, sample_uv, 0.0).xy;
        average += sampled * params.weights[ix].xy;
    }
    
    
    let value = select(vertical, float2(average.x - average.y, average.y), average);
    var mask = 1.0;
    if (params.edge_mask_enabled != 0u) {
        mask = edge_mask(uv, params.edge_width, params.edge_pow);
    }
    let result = ((value * 0.999) * mask) * float2(params.pressure_feedback, params.divergence_feedback);
    wp_store(destination, int2(id.xy), float4(result, 0.0, 0.0));
}


