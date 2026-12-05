// WP06: runtime-composed source candidate: ninja_solver_divergence_rgba16float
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
    float2 world_offset_delta;
    float brush_puncture;
    float divergence_mult;
    uint crude_pressure_solver;
    uint _padding0;
    uint _padding1;
    uint _padding2;
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> params : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> advection_previous : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState grid_sampler : register(s2, space0);
[[vk::image_format("rgba16f")]] [[vk::binding(3, 0)]] RWTexture2D<float4> destination : register(u3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> pressure_previous : register(t4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> painter_previous : register(t5, space0);

[shader("compute")]
[numthreads(8,8,1)]
void divergence(uint3 id : SV_DispatchThreadID) {
    let size = djk_dimensions(destination);
    if ((any(id.xy >= size))) { return; }
    let uv = ninja_unit(id.xy, size);

    let texel_step = params.grid_cell_size * params.sim_speed_coefficient;
    let du = float2(texel_step.x, 0.0);
    let dv = float2(0.0, texel_step.y);
    let right = advection_previous.SampleLevel(grid_sampler, uv + du, 0.0).x;
    let left = advection_previous.SampleLevel(grid_sampler, uv - du, 0.0).x;
    let up = advection_previous.SampleLevel(grid_sampler, uv + dv, 0.0).y;
    let down = advection_previous.SampleLevel(grid_sampler, uv - dv, 0.0).y;
    let div = (right - left) + (up - down); 
    
    let painter_index = ninja_unit_to_index(uv, djk_dimensions(painter_previous));
    let paint = painter_previous.Load(int3(painter_index, 0)).z;
    let mult = djk_select(params.divergence_mult, min(0.5, params.divergence_mult),
        params.crude_pressure_solver != 0u);
    let g = clamp((paint * (params.brush_puncture * 0.01) + div) * mult, -2.0, 2.0);

    let r = pressure_previous.SampleLevel(grid_sampler, uv + params.world_offset_delta, 0.0).x;
    destination[int2(id.xy)] = float4(r, g, 0.0, 0.0);
}
