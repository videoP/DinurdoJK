// Source: planar_debug.wgsl + post/fullscreen.wgsl#VertexOut.
#include "fullscreen.slang"
[[vk::binding(0, 0)]] Texture2DArray<float4> reflection_texture : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState reflection_sampler : register(s1, space0);
[shader("vertex")] FullscreenOut vs_main(uint index : SV_VertexID) { return fullscreenAlternate(index); }
[shader("fragment")] float4 fs_main(FullscreenOut input) : SV_Target0 {
    float2 uv=clamp(input.uv,0.0,1.0);
    float4 reflected=reflection_texture.Sample(reflection_sampler,float3(uv,0.0));
    float edge=min(min(uv.x,1.0-uv.x),min(uv.y,1.0-uv.y));
    if(edge<0.012) return float4(1.0,0.1,0.8,1.0);
    return float4(reflected.rgb,1.0);
}
