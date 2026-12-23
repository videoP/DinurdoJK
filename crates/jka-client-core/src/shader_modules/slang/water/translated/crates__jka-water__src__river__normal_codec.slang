// WP04 translated source fragment: crates/jka-water/src/river/normal_codec.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




uint river_pack_normal(float3 n) {
    var p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    if (n.z < 0.0) {
        p = (float2(1.0) - abs(p.yx)) * select(p >= float2(0.0), float2(1.0), float2(-1.0));
    }
    return wp_pack_snorm(p);
}
float3 river_unpack_normal(uint packed) {
    if (packed == 0u) { return float3(0.0, 0.0, 1.0); }
    let e = wp_unpack_snorm(packed);
    var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(n.x >= 0.0, -t, t);
    n.y += select(n.y >= 0.0, -t, t);
    return normalize(n);
}


