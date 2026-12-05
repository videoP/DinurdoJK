// WP06: runtime-composed source candidate: ninja_solver_pressure_rgba32float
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
    uint sample_count;
    uint step_index;
    uint sim_area_clamp;
    uint edge_mask_enabled;
    float pressure_feedback;
    float divergence_feedback;
    float edge_width;
    float edge_pow;
    float4 weights[16];
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> pressure_previous : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState grid_sampler : register(s2, space0);
[[vk::image_format("rgba32f")]] [[vk::binding(3, 0)]] RWTexture2D<float4> destination : register(u3, space0);

float edge_mask(float2 uv, float width, float exponent) {
    let inv_width = 1.0 / max(width, 0.001);
    let t = abs(inv_width * (uv * 2.0) - float2(inv_width));
    return pow(clamp((inv_width - 0.01) - max(t.x, t.y), 0.0, 1.0), max(exponent, 0.01));
}

[shader("compute")]
[numthreads(8,8,1)]
void pressure(uint3 id : SV_DispatchThreadID) {
    let size = djk_dimensions(destination);
    if ((any(id.xy >= size))) { return; }
    let uv = ninja_unit(id.xy, size);
    let count = params.sample_count;
    let step = params.grid_cell_size * params.sim_speed_coefficient;
    let vertical = params.step_index != 0u;
    let direction = djk_select(float2(step.x, 0.0), float2(0.0, step.y), vertical);
    let offset_center = uv - direction * (float(count - 1u) / 2.0);
    let c = djk_select(0.0, 1.0, params.sim_area_clamp != 0u);
    var average = float2(0.0);

    for (var ix = 0u; ix <= count; ix += 1u) {
        let sample_uv = frac(min(max(offset_center + direction * (float2(float(ix)) - direction),
            float2(c - 1.0)), float2(2.0 - c)));
        let sampled = pressure_previous.SampleLevel(grid_sampler, sample_uv, 0.0).xy;
        average += sampled * params.weights[ix].xy;
    }

    let value = djk_select(average, float2(average.x - average.y, average.y), vertical);
    var mask = 1.0;
    if ((params.edge_mask_enabled != 0u)) {
        mask = edge_mask(uv, params.edge_width, params.edge_pow);
    }
    let result = ((value * 0.999) * mask) * float2(params.pressure_feedback, params.divergence_feedback);
    destination[int2(id.xy)] = float4(result, 0.0, 0.0);
}
