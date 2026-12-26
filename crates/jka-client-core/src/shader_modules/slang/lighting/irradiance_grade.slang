// r_ponlaiMapGrade on the models' light volume, once per change (ponlai_map_grade.rs).
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/tw_water_grade.slang"

struct VolumeInfo {
    float4x4 light_from_world;
    float4 falloff_intensity; // w: light units per texel unit
    float4 volume_enabled_pad;
};

[[vk::binding(0, 0)]] Texture3D<float4> source : register(t0, space0);      // cells x (1, 2, 3): sign in y, axis in z
[[vk::binding(1, 0)]] Texture3D<float4> daylight : register(t1, space0);    // one share per cell
[[vk::binding(2, 0)]] ConstantBuffer<DjkWaterGrade> water_grade : register(b2, space0);
[[vk::binding(3, 0)]] Texture3D<float4> water_grade_lut : register(t3, space0);
[[vk::binding(4, 0)]] SamplerState linear_sampler : register(s4, space0);
[[vk::binding(5, 0)]] ConstantBuffer<VolumeInfo> info : register(b5, space0);
[[vk::binding(6, 0)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> graded : register(u6, space0);

#include "djk_shared/map_grade.slang"

[shader("compute")]
[numthreads(4, 4, 4)]
void main(uint3 id : SV_DispatchThreadID) {
    uint width, height, depth;
    graded.GetDimensions(width, height, depth);
    if (any(id >= uint3(width, height, depth))) { return; }
    uint3 cells;
    daylight.GetDimensions(cells.x, cells.y, cells.z);
    let texel = source.Load(int4(int3(id), 0));
    let share = daylight.Load(int4(int3(id % cells), 0)).r;
    let intensity = max(info.falloff_intensity.w, 1e-6);
    graded[id] = float4(map_graded_daylight(texel.rgb * intensity, share, linear_sampler) / intensity, texel.a);
}
