// WP04 translated source fragment: crates/blue-water-gpu/src/ninja_coast_adaptive.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.
[[vk::binding(0, 5)]] Texture2D<float4> ninja_coarse_color : register(t0, space5);
[[vk::binding(1, 5)]] Texture2D<float> ninja_coarse_depth : register(t1, space5);
[[vk::binding(2, 5)]] StructuredBuffer<uint> ninja_coarse_tiles : register(t2, space5);
[[vk::binding(3, 5)]] ConstantBuffer<float4> ninja_coarse_params : register(b3, space5);

bool ninja_reconstructible(VertexOut wp_input) {
    let dimensions = int2(wp_dims(ninja_coarse_color));
    let tile = int2(wp_input.clip.xy) / 16;
    let across = (dimensions.x + 7) / 8;
    if (ninja_coarse_tiles[tile.y * across + tile.x] != 0u) { return false; }
    
    
    let coarse = min(int2(wp_input.clip.xy * camera.viewport.zw * float2(dimensions)), dimensions - 1);
    return abs(wp_input.clip.z - wp_load(ninja_coarse_depth, coarse, 0)) * 600.0 <= 0.5;
}

float4 ninja_reconstruct(VertexOut wp_input) {
    let color = wp_sample_level(ninja_coarse_color, ninja_clamp, wp_input.clip.xy * camera.viewport.zw, 0.0);
    return ninja_adaptive_debug(float4(color.rgb, 1.0), float3(0.05, 0.9, 0.15));
}

float4 ninja_adaptive_debug(float4 color, float3 tint) {
    if (ninja_coarse_params.z <= 0.5) { return color; }
    return float4(lerp(color.rgb, tint, 0.65), color.a);
}


