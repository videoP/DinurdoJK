#include "fullscreen.slang"
[shader("vertex")] float4 vertex(uint index : SV_VertexID) : SV_Position {return fullscreenAlternate(index).position;}
[[vk::binding(0, 0)]] Texture2D<float4> image : register(t0, space0);
[shader("fragment")] float4 fragment(float4 p:SV_Position):SV_Target0 {return image.Load(int3(int2(p.xy),0));}
