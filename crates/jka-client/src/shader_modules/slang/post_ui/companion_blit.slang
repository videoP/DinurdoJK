#include "fullscreen.slang"
[shader("vertex")] float4 vs_main(uint index : SV_VertexID) : SV_Position {return fullscreenAlternate(index).position;}
[[vk::binding(0, 0)]] Texture2D<float4> scene_texture : register(t0, space0);
float3 scene_load(float4 position) {int2 dim=int2(dimensions(scene_texture));int2 p=clamp(int2(position.xy),int2(0),dim-1);return scene_texture.Load(int3(p,0)).rgb;}
[shader("fragment")] float4 fs_ldr(float4 position:SV_Position):SV_Target0 {return float4(scene_load(position),1.0);}
[shader("fragment")] float4 fs_hdr(float4 position:SV_Position):SV_Target0 {float3 x=scene_load(position);return float4(clamp(x*(2.51*x+0.03)/(x*(2.43*x+0.59)+0.14),0.0,1.0),1.0);}
