// Octahedral unit-normal codec for the sparse river pool (r_riverStorageMode 2;
// not Unreal). One u32: pack2x16snorm of the octahedral square, ~3e-5 per
// component, so about 1e-4 rad of error. +Z (the dry normal) packs to 0u and
// decodes to exactly +Z; the tile schedule compares the packed word.

uint river_pack_normal(float3 n) {
    var p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    if (n.z < 0.0) {
        p = (float2(1.0) - abs(p.yx)) * djk_select(float2(-1.0), float2(1.0), p >= float2(0.0));
    }
    return pack2x16snorm(p);
}

float3 river_unpack_normal(uint packed) {
    if (packed == 0u) { return float3(0.0, 0.0, 1.0); }
    let e = unpack2x16snorm(packed);
    var n = float3(e, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += djk_select(t, -t, n.x >= 0.0);
    n.y += djk_select(t, -t, n.y >= 0.0);
    return normalize(n);
}
