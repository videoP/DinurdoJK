// Native translation of display_finish.wgsl / original SDR finish equations.
struct Finish { float gamma; uint calibration; uint2 size; };
[[vk::binding(0,0)]] ConstantBuffer<Finish> settings;
[[vk::binding(1,0)]] Texture2D<float4> graded;
[[vk::binding(2,0)]] Texture2D<float> noise;
[shader("vertex")] float4 vertex(uint i:SV_VertexID):SV_Position {
    const float2 xy[3]={float2(-1.,-1.),float2(3.,-1.),float2(-1.,3.)};
    return float4(xy[i],0.,1.);
}
float calibration_mark(float2 at,float2 size) {
    float r=length(at-size*0.5)/(size.y*0.04);
    float px=1./(size.y*0.04);
    float disc=1.-smoothstep(0.4-px,0.4+px,r);
    float ring=smoothstep(0.75-px,0.75+px,r)*(1.-smoothstep(1.-px,1.+px,r));
    return max(disc,ring);
}
float3 finish_codes(float4 pixel) {
    int2 p=int2(floor(pixel.xy));
    float3 s=graded.Load(int3(p,0)).rgb;
    if(settings.calibration==1u) s=float3(calibration_mark(pixel.xy,float2(settings.size))*0.04);
    if(settings.gamma!=1.) s=pow(max(s,float3(0.)),float3(settings.gamma));
    float n=noise.Load(int3(p & int2(63),0));
    return s+float3((n-0.5)/255.);
}
float srgb_decode_channel(float c) {
    float s=clamp(c,0.,1.);
    return s<=0.04045?s/12.92:pow((s+0.055)/1.055,2.4);
}
[shader("fragment")] float4 finish_unorm(float4 pixel:SV_Position):SV_Target0 {
    return float4(finish_codes(pixel),1.);
}
[shader("fragment")] float4 finish_srgb(float4 pixel:SV_Position):SV_Target0 {
    float3 s=finish_codes(pixel);
    return float4(srgb_decode_channel(s.r),srgb_decode_channel(s.g),srgb_decode_channel(s.b),1.);
}
