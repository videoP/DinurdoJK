// WP05 source port; offline compiler/reflection and runtime parity pending.
// Reference: renderer/ninja_fog_volume_common.wgsl + ninja_fog_apply_msaa.wgsl (apply variant includes depth source)
uint2 djk_dimensions(Texture2DMS<float> tex) { uint w,h,samples; tex.GetDimensions(w,h,samples); return uint2(w,h); }
uint djk_samples(Texture2DMS<float> tex) { uint w,h,samples; tex.GetDimensions(w,h,samples); return samples; }
#include "djk_shared/interface__NinjaVolumeParams_5011ca0509a2.slang"

[[vk::binding(0, 0)]] ConstantBuffer<NinjaVolumeParams> nv;
#include "djk_shared/screen__NINJA_VOLUME_GRID_PIXEL_SIZE_66ac3bde4c05.slang"

float3 nv_forward() {
    return nv_world_ray(float2(0.5, 0.5));
}
#include "djk_shared/screen__nv_depth_from_zslice_4f2c81ebbbea.slang"

[[vk::binding(3, 0)]] Texture2DMS<float> ninja_fog_scene_depth;

float ninja_fog_device_depth(int2 pixel) {
    var nearest = 0.0;
    let sample_count = djk_samples(ninja_fog_scene_depth);
    for (var sample = 0u; sample < sample_count; sample += 1u) {
        nearest = max(nearest, ninja_fog_scene_depth.Load(pixel, int(sample)));
    }
    return nearest;
}
#include "djk_shared/helpers__declarations_3bdd622d8739.slang"
[[vk::binding(2, 0)]] SamplerState nv_integrated_sampler;
#include "djk_shared/interface__NinjaApplyOut_83e8fb5be046.slang"
