// WP04 source candidate, offline assembled before translation.
// Exact concatenation
#include "../translated/wp04_compat.slang"
#include "djk_shared/water__river_foam_rand3d_pcg16_044d3965642c.slang"
[[vk::binding(1, 0)]] Texture2DArray<float4> water : register(t1, space0); 
[[vk::binding(2, 0)]] Texture2D<float4> normal_grid : register(t2, space0); 
[[vk::binding(3, 0)]] Texture2D<float4> foam_previous : register(t3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> foam_output : register(u4, space0);
[[vk::binding(5, 0)]] SamplerState grid_sampler : register(s5, space0); 
#include "djk_shared/water__init_foam_3194e9d3570e.slang"

func wp_array_cfdd4dbe90(a0: float3, a1: float3, a2: float3, a3: float3) -> float3[4] { var a: float3[4] = {a0, a1, a2, a3}; return a; }
