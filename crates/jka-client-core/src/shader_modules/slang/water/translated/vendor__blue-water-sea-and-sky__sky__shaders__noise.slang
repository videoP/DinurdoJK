// WP04 translated source fragment: vendor/blue-water-sea-and-sky/sky/shaders/noise.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


uint mx_rotl32(uint x, uint k) {
    return (x << k) | (x >> (32u - k));
}

uint mx_bjfinal(uint a_in, uint b_in, uint c_in) {
    var a = a_in;
    var b = b_in;
    var c = c_in;
    c ^= b; c -= mx_rotl32(b, 14u);
    a ^= c; a -= mx_rotl32(c, 11u);
    b ^= a; b -= mx_rotl32(a, 25u);
    c ^= b; c -= mx_rotl32(b, 16u);
    a ^= c; a -= mx_rotl32(c, 4u);
    b ^= a; b -= mx_rotl32(a, 14u);
    c ^= b; c -= mx_rotl32(b, 24u);
    return c;
}

uint mx_hash_int2(int x, int y) {
    let start = 0xdeadbeefu + (2u << 2u) + 13u;
    return mx_bjfinal(start + uint(x), start + uint(y), start);
}

uint mx_hash_int3(int x, int y, int z) {
    let start = 0xdeadbeefu + (3u << 2u) + 13u;
    return mx_bjfinal(start + uint(x), start + uint(y), start + uint(z));
}

uint3 mx_hash_vec3(int x, int y, int z) {
    let h = mx_hash_int3(x, y, z);
    return uint3(h & 0xffu, (h >> 8u) & 0xffu, (h >> 16u) & 0xffu);
}

float mx_fade(float t) {
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

float mx_negate_if(float value, bool b) {
    return select(b, -value, value);
}

float mx_gradient_float2(uint hash, float x, float y) {
    let h = hash & 7u;
    let u = select(h < 4u, x, y);
    let v = 2.0 * select(h < 4u, y, x);
    return mx_negate_if(u, (h & 1u) != 0u) + mx_negate_if(v, (h & 2u) != 0u);
}

float mx_gradient_float3(uint hash, float x, float y, float z) {
    let h = hash & 15u;
    let u = select(h < 8u, x, y);
    let v = select(h < 4u, y, select(h == 12u || h == 14u, x, z));
    return mx_negate_if(u, (h & 1u) != 0u) + mx_negate_if(v, (h & 2u) != 0u);
}

float3 mx_gradient_vec3(uint3 hash, float x, float y, float z) {
    return float3(mx_gradient_float3(hash.x, x, y, z), mx_gradient_float3(hash.y, x, y, z), mx_gradient_float3(hash.z, x, y, z));
}

float mx_bilerp(float v0, float v1, float v2, float v3, float s, float t) {
    let s1 = 1.0 - s;
    return (1.0 - t) * (v0 * s1 + v1 * s) + t * (v2 * s1 + v3 * s);
}

float mx_trilerp(float v0, float v1, float v2, float v3, float v4, float v5, float v6, float v7, float s, float t, float r) {
    let s1 = 1.0 - s;
    let t1 = 1.0 - t;
    let r1 = 1.0 - r;
    return r1 * (t1 * (v0 * s1 + v1 * s) + t * (v2 * s1 + v3 * s)) + r * (t1 * (v4 * s1 + v5 * s) + t * (v6 * s1 + v7 * s));
}

float3 mx_trilerp3(float3 v0, float3 v1, float3 v2, float3 v3, float3 v4, float3 v5, float3 v6, float3 v7, float s, float t, float r) {
    let s1 = 1.0 - s;
    let t1 = 1.0 - t;
    let r1 = 1.0 - r;
    return r1 * (t1 * (v0 * s1 + v1 * s) + t * (v2 * s1 + v3 * s)) + r * (t1 * (v4 * s1 + v5 * s) + t * (v6 * s1 + v7 * s));
}


float mx_noise_float2(float2 p) {
    let cell = floor(p);
    let X = int(cell.x);
    let Y = int(cell.y);
    let fx = p.x - cell.x;
    let fy = p.y - cell.y;
    let u = mx_fade(fx);
    let v = mx_fade(fy);
    let result = mx_bilerp(
        mx_gradient_float2(mx_hash_int2(X, Y), fx, fy),
        mx_gradient_float2(mx_hash_int2(X + 1, Y), fx - 1.0, fy),
        mx_gradient_float2(mx_hash_int2(X, Y + 1), fx, fy - 1.0),
        mx_gradient_float2(mx_hash_int2(X + 1, Y + 1), fx - 1.0, fy - 1.0),
        u, v);
    return 0.6616 * result;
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


float3 mx_noise_vec3(float3 p) {
    let cell = floor(p);
    let X = int(cell.x);
    let Y = int(cell.y);
    let Z = int(cell.z);
    let f = p - cell;
    let u = mx_fade(f.x);
    let v = mx_fade(f.y);
    let w = mx_fade(f.z);
    let result = mx_trilerp3(
        mx_gradient_vec3(mx_hash_vec3(X, Y, Z), f.x, f.y, f.z),
        mx_gradient_vec3(mx_hash_vec3(X + 1, Y, Z), f.x - 1.0, f.y, f.z),
        mx_gradient_vec3(mx_hash_vec3(X, Y + 1, Z), f.x, f.y - 1.0, f.z),
        mx_gradient_vec3(mx_hash_vec3(X + 1, Y + 1, Z), f.x - 1.0, f.y - 1.0, f.z),
        mx_gradient_vec3(mx_hash_vec3(X, Y, Z + 1), f.x, f.y, f.z - 1.0),
        mx_gradient_vec3(mx_hash_vec3(X + 1, Y, Z + 1), f.x - 1.0, f.y, f.z - 1.0),
        mx_gradient_vec3(mx_hash_vec3(X, Y + 1, Z + 1), f.x, f.y - 1.0, f.z - 1.0),
        mx_gradient_vec3(mx_hash_vec3(X + 1, Y + 1, Z + 1), f.x - 1.0, f.y - 1.0, f.z - 1.0),
        u, v, w);
    return 0.982 * result;
}


float mx_fractal_noise_float(float3 p_in, int octaves, float lacunarity, float diminish) {
    var p = p_in;
    var result = 0.0;
    var amplitude = 1.0;
    for (var i = 0; i < octaves; i++) {
        result += amplitude * mx_noise_float3(p);
        amplitude *= diminish;
        p *= lacunarity;
    }
    return result;
}


