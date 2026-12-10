#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreen(index);}
[[vk::binding(0, 0)]] Texture2DMS<float> scene_depth : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float> prepass_depth : register(t1, space0);
[shader("fragment")] float fs_main(FullscreenOut input):SV_Target0 {
    uint w,h;uint count;scene_depth.GetDimensions(w,h,count);
    float2 dims_f=float2(w,h);int2 maximum=int2(w,h)-1;
    int2 pixel=clamp(int2(clamp(input.uv,0.0,0.999999)*dims_f),int2(0),maximum);
    float nearest_depth=0.0;
    for(uint sample=0;sample<count;sample++)nearest_depth=max(nearest_depth,scene_depth.Load(pixel,int(sample)));
    return nearest_depth;
}
