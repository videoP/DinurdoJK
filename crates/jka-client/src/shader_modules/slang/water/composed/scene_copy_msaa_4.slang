// WP04 source candidate, offline assembled before translation.
// Sample count statically expanded; nearest reversed-depth sample and matching color
#include "../translated/wp04_compat.slang"
[[vk::binding(0, 0)]] Texture2DMS<float4> color_in : register(t0, space0);
[[vk::binding(1, 0)]] Texture2DMS<float> depth_in : register(t1, space0);
struct Output {
    [[vk::location(0)]] float4 color : SV_Target0;
    float depth : SV_Depth;
};[shader("vertex")]
float4 vertex(uint i : SV_VertexID) : SV_Position {let p=wp_array_e1a1b28256(float2(-1.0,-1.0),float2(3.0,-1.0),float2(-1.0,3.0));return float4(p[i],0.0,1.0);}
 [shader("fragment")]
Output fragment(float4 position : SV_Position) {let p=int2(position.xy);var nearest = 0.0; var wp_sample_value = 0; for (var i = 0; i < 4; i += 1) { let d = wp_load(depth_in, p, i); if (d > nearest) { nearest=d; wp_sample_value=i; } } return Output(wp_load(color_in, p, wp_sample_value),nearest);}
 [shader("fragment")]
float fragment_depth(float4 position : SV_Position) : SV_Depth {let p=int2(position.xy);var nearest=0.0; for (var i=0; i<4;i+=1) { nearest=max(nearest,wp_load(depth_in, p, i)); } return nearest;}
func wp_array_e1a1b28256(a0: float2, a1: float2, a2: float2) -> float2[3] { var a: float2[3] = {a0, a1, a2}; return a; }
