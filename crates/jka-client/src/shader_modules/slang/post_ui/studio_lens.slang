// Live on Vulkan (renderer/ui_slang.rs). Keep in step with studio_lens.wgsl.
#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreen(index);}
struct Lens {float4 viewport;float4 optics;float4 projection;};
[[vk::binding(0, 0)]] Texture2D<float4> image : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState image_sampler : register(s1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> depths : register(t2, space0);
[[vk::binding(3, 0)]] ConstantBuffer<Lens> lens : register(b3, space0);
[shader("fragment")] float4 fs_main(FullscreenOut input):SV_Target0 {
    float2 size=lens.projection.zw;
    int2 pixel=int2(clamp(input.uv*size,0.0,size-1.0));
    float radial=max(depths.Load(int3(pixel,0)).r,0.01);
    float2 ndc=((input.uv*size-lens.viewport.xy)/lens.viewport.zw)*2.0-1.0;
    float z=radial*rsqrt(1.0+dot(ndc*lens.projection.xy,ndc*lens.projection.xy));
    float focus=max(lens.optics.x,0.01),f=lens.optics.z;
    float radius=clamp(0.5*f*f/(max(lens.optics.y,0.7)*max(focus*25.4-f,0.01))*abs(z-focus)/max(z,0.01)*lens.viewport.z/36.0,0.0,24.0);
    if(radius<0.2)return image.SampleLevel(image_sampler,input.uv,0);
    float2 lo=(lens.viewport.xy+0.5)/size,hi=(lens.viewport.xy+lens.viewport.zw-0.5)/size;
    float4 color=0.0;
    for(uint i=0;i<32u;i++) {float angle=float(i)*2.39996323;float r=radius*sqrt((float(i)+0.5)/32.0);
        float2 uv=clamp(input.uv+float2(cos(angle),sin(angle))*r/size,lo,hi);color+=image.SampleLevel(image_sampler,uv,0);}
    return color/32.0;
}
