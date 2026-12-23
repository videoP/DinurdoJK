
float hash12(float2 x) {
    var p = asuint(x);
    p = uint2(1103515245u) * ((p >> uint2(1u)) ^ p.yx);
    let h32 = 1103515245u * (p.x ^ (p.y >> 3u));
    let n = h32 ^ (h32 >> 16u);
    return float(n) * (1.0 / 4294967295.0);
}
