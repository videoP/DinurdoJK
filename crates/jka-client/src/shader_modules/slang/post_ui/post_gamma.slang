#include "fullscreen.slang"
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VulkanVertexID) {return fullscreen(index);}
#include "color.slang"
struct GammaSettings {float4 values; float4 flags;};
[[vk::binding(0, 0)]] Texture2D<float4> scene_texture : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState scene_sampler : register(s1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<GammaSettings> settings : register(b2, space0);
[[vk::binding(3, 0)]] Texture3D<float4> color_lut_texture : register(t3, space0);
[[vk::binding(4, 0)]] SamplerState color_lut_sampler : register(s4, space0);
[[vk::binding(5, 0)]] Texture2D<float4> jk2_gamma_lut : register(t5, space0);
float3 jk2_gamma_lut_rgb(float3 linear) {
    float3 uv=(sqrt(clamp(linear,0.0,1.0))*1023.0+0.5)/1024.0;
    return float3(jk2_gamma_lut.SampleLevel(color_lut_sampler,float2(uv.r,0.5),0).r,
        jk2_gamma_lut.SampleLevel(color_lut_sampler,float2(uv.g,0.5),0).r,
        jk2_gamma_lut.SampleLevel(color_lut_sampler,float2(uv.b,0.5),0).r);
}
float3 apply_color_lut(float3 color) {
    float strength=clamp(settings.values.y,0.0,1.0);
    if (strength<=0.001) return color;
    float scale=settings.flags.y>0.5?max(1.0,max(color.r,max(color.g,color.b))):1.0;
    float3 coord_input=clamp(color/scale,0.0,1.0);
    if (settings.flags.w>1.5) coord_input=sqrt(coord_input);
    float3 coord=(coord_input*32.0+0.5)/33.0;
    return lerp(color,color_lut_texture.Sample(color_lut_sampler,coord).rgb*scale,strength);
}
[shader("fragment")] float4 fs_main(FullscreenOut input) : SV_Target0 {
    float3 color=scene_texture.Sample(scene_sampler,clamp(input.uv,0.0,1.0)).rgb;
    float gamma=max(settings.values.x,0.05);
    float3 corrected=color*exp2(settings.values.w);
    bool jk2_sdr=settings.flags.w>0.5;
    if (!(jk2_sdr && settings.flags.w>1.5)) {
        if (jk2_sdr && (abs(gamma-1.0)>0.001 || settings.flags.z>0.5)) corrected=jk2_gamma_lut_rgb(corrected);
        else if (abs(gamma-1.0)>0.001) corrected=pow(max(corrected,0.0),1.0/gamma);
    }
    corrected=apply_color_lut(corrected);
    if (settings.values.z>0.5) corrected*=1.0-smoothstep(0.28,0.78,distance(input.uv,float2(0.5)))*0.28;
    if (settings.flags.z>0.5 && !jk2_sdr) corrected*=2.0;
    if (settings.flags.y<0.5) corrected=output_dither_srgb8(corrected,input.position.xy);
    return float4(corrected,1.0);
}
