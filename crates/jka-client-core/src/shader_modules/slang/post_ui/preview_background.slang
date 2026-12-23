// Live on Vulkan (renderer/ui_slang.rs). Keep in step with the WGSL in renderer/frame/preview_background.rs, the other-backend path.
#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs(uint index : SV_VulkanVertexID) {return fullscreenAlternate(index);}
struct Crop {float4 values;};
[[vk::binding(0, 0)]] Texture2D<float4> backdrop : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState linear_sampler : register(s1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<Crop> crop : register(b2, space0);
[shader("fragment")] float4 fs(FullscreenOut v):SV_Target0 {
    if(crop.values.z>0.5) {uint2 cell=uint2(floor(v.uv*crop.values.xy/12.0));float shade=(cell.x+cell.y)%2u==1u?0.70:1.0;return float4(float3(shade),1.0);}
    float2 uv=(v.uv-0.5)*crop.values.xy+0.5;
    return float4(backdrop.Sample(linear_sampler,uv).rgb*0.72,1.0);
}
