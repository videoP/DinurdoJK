// WP04 source candidate, offline assembled before translation.
// Sample count statically expanded; nearest reversed-depth sample and matching color
#include "../translated/wp04_compat.slang"
[[vk::binding(0, 0)]] Texture2D<float4> color_in : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float> depth_in : register(t1, space0);
struct Output {
    [[vk::location(0)]] float4 color : SV_Target0;
    float depth : SV_Depth;
};[shader("vertex")]
float4 vertex(uint i : SV_VertexID) : SV_Position {let p=wp_array_e1a1b28256(float2(-1.0,-1.0),float2(3.0,-1.0),float2(-1.0,3.0));return float4(p[i],0.0,1.0);}
 [shader("fragment")]
Output fragment(float4 position : SV_Position) {let p=int2(position.xy);return Output(wp_load(color_in, p, 0),wp_load(depth_in, p, 0));}
 [shader("fragment")]
float fragment_depth(float4 position : SV_Position) : SV_Depth {let p=int2(position.xy);return wp_load(depth_in, p, 0);}
func wp_array_e1a1b28256(a0: float2, a1: float2, a2: float2) -> float2[3] { var a: float2[3] = {a0, a1, a2}; return a; }
