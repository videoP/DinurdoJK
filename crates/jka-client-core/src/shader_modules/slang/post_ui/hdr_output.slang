// Live on Vulkan (renderer/ui_slang.rs). Keep in step with hdr_output.wgsl.
#include "fullscreen.slang"
[shader("vertex")] float4 vs_main(uint index : SV_VulkanVertexID) : SV_Position {return fullscreen(index).position;}
struct OutputSettings {float4 values;};
[[vk::binding(0, 0)]] Texture2D<float4> image : register(t0, space0);
[[vk::binding(1, 0)]] ConstantBuffer<OutputSettings> settings : register(b1, space0);
float3 pq(float3 nits) {
    float3 p=pow(clamp(nits/10000.0,0.0,1.0),2610.0/16384.0);
    return pow((3424.0/4096.0+(2413.0/128.0)*p)/(1.0+(2392.0/128.0)*p),2523.0/32.0);
}
float3 srgb(float3 linear) {
    float3 c=max(linear,0.0); return select(c<=0.0031308,12.92*c,1.055*pow(c,1.0/2.4)-0.055);
}
float3 sdr_tonemap(float3 c) {return clamp(c*(2.51*c+0.03)/(c*(2.43*c+0.59)+0.14),0.0,1.0);}
float3 hdr_rolloff(float3 c,float headroom) {
    float brightest=max(c.r,max(c.g,c.b));if(brightest<=1.0)return c;
    float shoulder=max(headroom-1.0,0.0001);
    float mapped=1.0+shoulder*(1.0-exp(-(brightest-1.0)/shoulder));return c*mapped/brightest;
}
[shader("fragment")] float4 fs_output(float4 position:SV_Position):SV_Target0 {
    float3 color=max(image.Load(int3(int2(position.xy),0)).rgb,0.0);
    uint encoding=uint(settings.values.x);
    if (encoding==0u||encoding==3u) {
        float strength=clamp(settings.values.w,0.0,1.0);
        if(strength>0.0)color=lerp(color,sdr_tonemap(color),strength);
        if(encoding==3u)color=srgb(color);return float4(color,1.0);
    }
    float white=max(settings.values.y,80.0),peak=max(settings.values.z,white);
    float rolloff=clamp(settings.values.w,0.0,1.0);
    if(rolloff>0.0)color=lerp(color,hdr_rolloff(color,peak/white),rolloff);
    color=min(color*white,peak);if(encoding==1u)return float4(color/80.0,1.0);
    float3 rec2020=float3(0.6274040,0.0690970,0.0163916)*color.r
        +float3(0.3292820,0.9195400,0.0880132)*color.g
        +float3(0.0433136,0.0113612,0.8955950)*color.b;
    return float4(pq(rec2020),1.0);
}
[shader("fragment")] float4 fs_ui(float4 position:SV_Position):SV_Target0 {
    float4 ui=image.Load(int3(int2(position.xy),0));if(ui.a<=0.00001)return float4(0.0);
    float3 gamma=clamp(ui.rgb/ui.a,0.0,1.0);
    float3 linear=select(gamma<=0.04045,gamma/12.92,pow((gamma+0.055)/1.055,2.4));
    return float4(linear*ui.a,ui.a);
}
[shader("fragment")] float4 fs_capture_alpha(float4 position:SV_Position):SV_Target0 {
    float4 scene=image.Load(int3(int2(position.xy),0));float coverage=clamp(scene.a,0.0,1.0);
    float reference_alpha=coverage>0.00001?coverage:1.0;
    float3 rgb=max(scene.rgb,0.0)/reference_alpha;
    float strength=clamp(settings.values.w,0.0,1.0);
    float3 premult=clamp(lerp(rgb,sdr_tonemap(rgb),strength)*reference_alpha,0.0,1.0);
    float minimum_alpha=max(coverage,max(premult.r,max(premult.g,premult.b)));
    float alpha=ceil(minimum_alpha*255.0)/255.0;
    return float4(premult/max(alpha,0.00001),alpha);
}
