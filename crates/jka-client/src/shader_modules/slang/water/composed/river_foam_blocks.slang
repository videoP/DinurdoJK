// WP04 source candidate, offline assembled before translation.
// 
#include "../translated/wp04_compat.slang"
#include "djk_shared/water__river_foam_rand3d_pcg16_044d3965642c.slang"
[[vk::binding(1, 0)]] Texture2DArray<float4> water : register(t1, space0); 
[[vk::binding(2, 0)]] Texture2D<float4> normal_grid : register(t2, space0); 
[[vk::binding(3, 0)]] Texture2D<float4> foam_previous : register(t3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> foam_output : register(u4, space0);
[[vk::binding(5, 0)]] SamplerState grid_sampler : register(s5, space0); 
#include "djk_shared/water__init_foam_3194e9d3570e.slang"


[[vk::binding(6, 0)]] ConstantBuffer<uint4> foam_blocks : register(b6, space0); 
[[vk::binding(7, 0)]] StructuredBuffer<uint> foam_block_flags : register(t7, space0);
[shader("compute")]
[numthreads(8, 8, 1)]
void foam_stage_blocks(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= wp_dims(foam_output))) { return; }
    let block = int2(id.xy / 16u);
    let grid = int2(foam_blocks.xy);
    var live = false;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let b = block + int2(x, y);
            if (all(b >= int2(0)) && all(b < grid) && foam_block_flags[b.y * grid.x + b.x] != 0u) {
                live = true;
            }
        }
    }
    if (!live) {
        wp_store(foam_output, id.xy, float4(0.0));
        return;
    }
    river_foam_cell(id.xy);
}

func wp_array_cfdd4dbe90(a0: float3, a1: float3, a2: float3, a3: float3) -> float3[4] { var a: float3[4] = {a0, a1, a2, a3}; return a; }
