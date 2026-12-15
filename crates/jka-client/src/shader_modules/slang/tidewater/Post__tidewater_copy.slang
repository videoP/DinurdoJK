// DJK_ROW_MAJOR
#include "djk_shared/tw_post_fullscreen.slang"
[[vk::binding(2,0)]] SamplerState smpLinearClamp;
[[vk::binding(10,1)]] Texture2D<float4> sourceTex;
[shader("fragment")] float4 fs(FSIn v):SV_Target0 { return sourceTex.SampleLevel(smpLinearClamp,v.uv,0.0); }
