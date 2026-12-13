
uint hash_u32(uint x0) {
    var x = x0;
    x = x ^ (x >> 16u);
    x = x * 0x7feb352du;
    x = x ^ (x >> 15u);
    x = x * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return x;
}

float hash01(uint seed) {
    return float(hash_u32(seed) & 0x00ffffffu) / 16777215.0;
}
