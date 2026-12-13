// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"




struct RiverFoamField {
    float4x4 unit_to_world;
    float4 seed;
    float4 noise;
    float4 grid;
    float4 sim;
    float4 frame;
    float4 emission;
};[[vk::binding(0, 0)]] ConstantBuffer<RiverFoamField> foam : register(b0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> water : register(t1, space0); 
[[vk::binding(2, 0)]] Texture2D<float4> normal_grid : register(t2, space0); 
[[vk::binding(3, 0)]] Texture2D<float4> foam_previous : register(t3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> foam_output : register(u4, space0);
[[vk::binding(5, 0)]] SamplerState grid_sampler : register(s5, space0); 
#include "djk_shared/water__init_foam_3194e9d3570e.slang"


