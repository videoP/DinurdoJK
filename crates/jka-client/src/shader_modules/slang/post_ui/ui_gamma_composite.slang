// Live on Vulkan (renderer/ui_slang.rs). Keep in step with renderer/ui_gamma_composite.wgsl, the other-backend path.
#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreenAlternate(index);}
#include "color.slang"
struct UiGamma {float gamma; float srgb; float unused1; float unused2;};
[[vk::binding(0, 0)]] Texture2D<float4> src : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState src_sampler : register(s1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<UiGamma> control : register(b2, space0);
[shader("fragment")] float4 fs_main(FullscreenOut input) : SV_Target0 {
    float4 premul=src.Sample(src_sampler,input.uv);
    if (premul.a<=0.00001) return float4(0.0);
    float3 ui_color=clamp(premul.rgb/premul.a,0.0,1.0);
    float3 encoded=control.srgb>0.5?encode_srgb(ui_color):ui_color;
    float3 corrected=pow(encoded,control.gamma);
    float3 linear=control.srgb>0.5?decode_srgb(corrected):corrected;
    return float4(linear*premul.a,premul.a);
}
