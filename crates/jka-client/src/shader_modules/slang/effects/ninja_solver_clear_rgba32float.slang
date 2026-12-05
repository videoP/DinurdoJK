// WP06: runtime-composed source candidate: ninja_solver_clear_rgba32float
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
float2 ninja_unit(uint2 index, uint2 dimensions) {
    return (float2(index) + float2(0.5)) / float2(dimensions);
}

int2 ninja_unit_to_index(float2 unit, uint2 dimensions) {
    return int2(round(unit * float2(dimensions) - float2(0.5)));
}

[[vk::image_format("rgba32f")]] [[vk::binding(3, 0)]] RWTexture2D<float4> destination : register(u3, space0);

[shader("compute")]
[numthreads(8,8,1)]
void clear_grid(uint3 id : SV_DispatchThreadID) {
    if ((any(id.xy >= djk_dimensions(destination)))) { return; }
    destination[int2(id.xy)] = float4(0.0);
}
