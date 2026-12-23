// Keep in step with renderer/view_projection.wgsl and the CPU HUD forward lens.
#include "fullscreen.slang"
struct Params { float4 extents; float4 lens; };
[[vk::binding(0, 0)]] Texture2D<float4> source : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState samp : register(s1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<Params> params : register(b2, space0);
[shader("vertex")] FullscreenOut vs_main(uint i : SV_VulkanVertexID) { return fullscreenAlternate(i); }
[shader("fragment")] float4 fs_main(FullscreenOut input) : SV_Target0 {
    float2 p = (input.uv*float2(2.0,-2.0)+float2(-1.0,1.0))*params.extents.zw;
    uint mode = uint(params.lens.x);
    float strength = params.lens.y;
    float2 q = p;
    if (mode == 1u) {
        float d = strength;
        float a = d+1.0;
        float lon = atan2(p.x,a)+asin(clamp(p.x*d/sqrt(a*a+p.x*p.x),-1.0,1.0));
        float c = cos(lon);
        q = float2(tan(lon),p.y*(d+c)/(a*c));
    } else if (mode == 2u) {
        float r = strength * length(p);
        if (r > 0.000001) q = p*(tan(r)/r);
    } else if (mode == 3u) {
        float2 angle = strength * p;
        q = float2(tan(angle.x),tan(angle.y)/cos(angle.x))/strength;
    }
    float2 uv = q/params.extents.xy*float2(0.5,-0.5)+0.5;
    return source.SampleLevel(samp,saturate(uv),0.0);
}
