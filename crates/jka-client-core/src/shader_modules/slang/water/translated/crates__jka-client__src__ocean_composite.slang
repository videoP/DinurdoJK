// WP04 translated source fragment: crates/jka-client-core/src/ocean_composite.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.
[[vk::binding(0, 0)]] Texture2D<float4> color : register(t0, space0);
[shader("vertex")]
float4 vs_main(uint id : SV_VertexID) : SV_Position {
    let xy = float2(float((id << 1u) & 2u), float(id & 2u));
    return float4(xy * 2.0 - 1.0, 0.0, 1.0);
}
[shader("fragment")]
[[vk::location(0)]] float4 fs_main(float4 p : SV_Position) : SV_Target0 {
    return wp_load(color, int2(p.xy), 0);
}


