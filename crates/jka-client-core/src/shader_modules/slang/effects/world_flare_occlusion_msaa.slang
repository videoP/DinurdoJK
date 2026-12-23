// WP06: port of world_flare_occlusion_msaa.wgsl, including referenced named WGSL sections.
// Live on Vulkan. Keep in step with world_flare_occlusion.wgsl (MSAA), the other-backend path.
struct FlareCamera {
    column_major float4x4 view_proj;
    float4 right;
    float4 up;
    float4 eye;
    float4 viewport_time;
    uint4 frame;
};
#include "djk_shared/interface__Flare_b62e26d21536.slang"
[[vk::binding(1, 0)]] StructuredBuffer<Flare> flares : register(t1, space0);
[[vk::binding(2, 0)]] Texture2DMS<float> scene_depth : register(t2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<FlareState> states : register(u3, space0);

#ifndef DJK_MSAA_SAMPLES
#define DJK_MSAA_SAMPLES 4
#endif
float nearest_depth(int2 pixel) {
    float d = 0.0;
    for (int i = 0; i < DJK_MSAA_SAMPLES; ++i)
        d = max(d, scene_depth.Load(pixel, i));
    return d;
}
#include "djk_shared/interface__cs_main_6cf05683385c.slang"
