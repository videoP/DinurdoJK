#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreen(index);}
[[vk::binding(0, 0)]] Texture2D<float> scene_depth : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float> prepass_depth : register(t1, space0);
[shader("fragment")] float fs_main(FullscreenOut input):SV_Target0 {
    uint w,h;scene_depth.GetDimensions(w,h);
    float2 dims_f=float2(w,h);int2 maximum=int2(w,h)-1;
    int2 pixel=clamp(int2(clamp(input.uv,0.0,0.999999)*dims_f),int2(0),maximum);
    return max(scene_depth.Load(int3(pixel,0)),0.0);
}
