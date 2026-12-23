// WP04 source candidate, offline assembled before translation.
// Extracted Rust raw string CONVERT
#include "../translated/wp04_compat.slang"

[[vk::binding(0, 0)]] Texture2DArray<float4> displacement_in : register(t0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> derivatives_in : register(t1, space0);
[[vk::binding(2, 0)]] Texture2DArray<float4> extras_in : register(t2, space0);
[[vk::binding(3, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> displacement_out : register(u3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> normal_out : register(u4, space0);
[[vk::binding(5, 0)]] StructuredBuffer<float4> crest_bounds : register(t5, space0);
[[vk::binding(6, 0)]] ConstantBuffer<float4> crest : register(b6, space0); 
[shader("compute")]
[numthreads(8, 8, 1)]
void convert(uint3 id : SV_DispatchThreadID) {
    let p = int2(id.xy);
    let layer = int(id.z);
    let d = wp_load(displacement_in, p, layer, 0);
    let slope = wp_load(derivatives_in, p, layer, 0);
    let extra = wp_load(extras_in, p, layer, 0);
    let horizontal = jka_crest_scale_from_bounds(crest_bounds[0], crest.y, crest.z, crest.x);
    
    
    
    
    
    
    let tag = select(crest.x > 0.5, -horizontal, d.w);
    wp_store(displacement_out, p, layer, float4(d.x * horizontal, d.y, -d.z * horizontal, tag));
    wp_store(normal_out, p, layer, float4(slope.x, -slope.y, 0.0, extra.y));
}


