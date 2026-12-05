#include "fullscreen.slang"
[shader("vertex")] float4 vs_main(uint index : SV_VertexID) : SV_Position {return fullscreenAlternate(index).position;}
[[vk::binding(0, 0)]] Texture2D<float4> source_texture : register(t0, space0);
[shader("fragment")] float4 fs_main(float4 position:SV_Position):SV_Target0 {return source_texture.Load(int3(int2(position.xy),0));}
