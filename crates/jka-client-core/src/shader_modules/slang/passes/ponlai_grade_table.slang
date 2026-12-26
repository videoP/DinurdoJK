// Ponlai's whole display grade as one lookup for the cached sky
// (grade_table.rs), over t = sqrt(x / (x + 1)) of each exposed linear channel.
[[vk::binding(0, 0)]] RWTexture3D<float4> table : register(u0, space0);
#include "djk_shared/tw_water_grade.slang"
[[vk::binding(1, 0)]] ConstantBuffer<DjkWaterGrade> water_grade : register(b1, space0);
[[vk::binding(2, 0)]] Texture3D<float4> water_grade_lut : register(t2, space0);
[[vk::binding(3, 0)]] SamplerState table_sampler : register(s3, space0);
[shader("compute")]
[numthreads(4, 4, 4)]
void main(uint3 id : SV_DispatchThreadID) {
    uint3 size;
    table.GetDimensions(size.x, size.y, size.z);
    if (any(id >= size)) { return; }
    float3 u = float3(id) / float3(size - 1u);
    u *= u;
    table[id] = float4(djkWaterGrade(u / max(1.0 - u, 0.0001), float3(0.0, 0.0, 0.0), 1.0, table_sampler), 1.0);
}
