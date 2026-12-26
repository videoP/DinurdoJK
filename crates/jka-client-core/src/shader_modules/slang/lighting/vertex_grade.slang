// r_ponlaiMapGrade on the map's own vertex light, while relighting is off (ponlai_map_grade.rs).
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/tw_water_grade.slang"

struct Receiver {
    uint gpu_index;
    float share;    // of the light that is daylight
    uint2 unused;
    float4 color;   // the map's own, display bytes
};

[[vk::binding(0, 0)]] StructuredBuffer<Receiver> receivers : register(t0, space0);
[[vk::binding(1, 0)]] RWStructuredBuffer<uint> world_vertex_words : register(u1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<DjkWaterGrade> water_grade : register(b2, space0);
[[vk::binding(3, 0)]] Texture3D<float4> water_grade_lut : register(t3, space0);
[[vk::binding(4, 0)]] SamplerState linear_sampler : register(s4, space0);
[[vk::binding(5, 0)]] ConstantBuffer<uint4> range : register(b5, space0); // x first receiver, y 1 to grade, 0 to restore

#include "djk_shared/map_grade.slang"

float3 decoded(float3 c) {
    return select(c <= float3(0.04045), c / 12.92, pow((max(c, float3(0.04045)) + 0.055) / 1.055, float3(2.4)));
}
float3 encoded(float3 c) {
    return select(c <= float3(0.0031308), c * 12.92, pow(max(c, float3(0.0031308)), float3(1.0 / 2.4)) * 1.055 - 0.055);
}

[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint count, stride;
    receivers.GetDimensions(count, stride);
    let index = id.x + range.x;
    if (index >= count) { return; }
    let receiver = receivers[index];
    var rgb = receiver.color.rgb;
    if (range.y != 0u && receiver.share > 0.0) { rgb = encoded(map_graded_daylight(decoded(rgb), receiver.share, linear_sampler)); }
    // GpuVertex: 15 words, color at 10.
    let at = receiver.gpu_index * 15u + 10u;
    world_vertex_words[at] = asuint(rgb.x);
    world_vertex_words[at + 1u] = asuint(rgb.y);
    world_vertex_words[at + 2u] = asuint(rgb.z);
}
