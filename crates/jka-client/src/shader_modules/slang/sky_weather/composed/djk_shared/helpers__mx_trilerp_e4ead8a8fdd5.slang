
float mx_trilerp(float v0, float v1, float v2, float v3, float v4, float v5, float v6, float v7, float s, float t, float r) {
    let s1 = 1.0 - s;
    let t1 = 1.0 - t;
    let r1 = 1.0 - r;
    return r1 * (t1 * (v0 * s1 + v1 * s) + t * (v2 * s1 + v3 * s)) + r * (t1 * (v4 * s1 + v5 * s) + t * (v6 * s1 + v7 * s));
}

float mx_gradient_float3(uint hash, float x, float y, float z) {
    let h = hash & 15u;
    let u = select(h < 8u, x, y);
    let v = select(h < 4u, y, select(h == 12u || h == 14u, x, z));
    return mx_negate_if(u, (h & 1u) != 0u) + mx_negate_if(v, (h & 2u) != 0u);
}

uint mx_hash_int3(int x, int y, int z) {
    let start = 0xdeadbeefu + (3u << 2u) + 13u;
    return mx_bjfinal(start + uint(x), start + uint(y), start + uint(z));
}

float mx_noise_float3(float3 p) {
    let cell = floor(p);
    let X = int(cell.x);
    let Y = int(cell.y);
    let Z = int(cell.z);
    let f = p - cell;
    let u = mx_fade(f.x);
    let v = mx_fade(f.y);
    let w = mx_fade(f.z);
    let result = mx_trilerp(
        mx_gradient_float3(mx_hash_int3(X, Y, Z), f.x, f.y, f.z),
        mx_gradient_float3(mx_hash_int3(X + 1, Y, Z), f.x - 1.0, f.y, f.z),
        mx_gradient_float3(mx_hash_int3(X, Y + 1, Z), f.x, f.y - 1.0, f.z),
        mx_gradient_float3(mx_hash_int3(X + 1, Y + 1, Z), f.x - 1.0, f.y - 1.0, f.z),
        mx_gradient_float3(mx_hash_int3(X, Y, Z + 1), f.x, f.y, f.z - 1.0),
        mx_gradient_float3(mx_hash_int3(X + 1, Y, Z + 1), f.x - 1.0, f.y, f.z - 1.0),
        mx_gradient_float3(mx_hash_int3(X, Y + 1, Z + 1), f.x, f.y - 1.0, f.z - 1.0),
        mx_gradient_float3(mx_hash_int3(X + 1, Y + 1, Z + 1), f.x - 1.0, f.y - 1.0, f.z - 1.0),
        u, v, w);
    return 0.982 * result;
}
