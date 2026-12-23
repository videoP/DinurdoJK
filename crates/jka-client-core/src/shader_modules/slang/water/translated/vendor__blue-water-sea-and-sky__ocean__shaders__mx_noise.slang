// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/mx_noise.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


uint mx_rotl(uint x, uint k) {
    return (x << k) | (x >> (32u - k));
}

uint mx_bjfinal(uint a_in, uint b_in, uint c_in) {
    var a = a_in;
    var b = b_in;
    var c = c_in;
    c ^= b;
    c -= mx_rotl(b, 14u);
    a ^= c;
    a -= mx_rotl(c, 11u);
    b ^= a;
    b -= mx_rotl(a, 25u);
    c ^= b;
    c -= mx_rotl(b, 16u);
    a ^= c;
    a -= mx_rotl(c, 4u);
    b ^= a;
    b -= mx_rotl(a, 14u);
    c ^= b;
    c -= mx_rotl(b, 24u);
    return c;
}

uint mx_hash_cell(int x, int y, int z) {
    
    let seed = 0xdeadbeefu + (3u << 2u) + 13u;
    return mx_bjfinal(seed + uint(x), seed + uint(y), seed + uint(z));
}

float mx_negate_if(float value, bool b) {
    return select(b, -value, value);
}

float mx_gradient_cell(uint hash, float x, float y, float z) {
    let h = hash & 15u;
    let u = select(h < 8u, x, y);
    let v = select(h < 4u, y, select(h == 12u || h == 14u, x, z));
    return mx_negate_if(u, (h & 1u) != 0u) + mx_negate_if(v, (h & 2u) != 0u);
}

float mx_fade(float t) {
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

float mx_trilerp(float va, float vb, float vc, float vd, float ve, float vf, float vg, float vh, float s, float t, float r) {
    let si = 1.0 - s;
    let ti = 1.0 - t;
    let ri = 1.0 - r;
    return ri * (ti * (va * si + vb * s) + t * (vc * si + vd * s)) + r * (ti * (ve * si + vf * s) + t * (vg * si + vh * s));
}


float mx_noise_float(float3 p) {
    let cell = floor(p);
    let X = int(cell.x);
    let Y = int(cell.y);
    let Z = int(cell.z);
    let fx = p.x - cell.x;
    let fy = p.y - cell.y;
    let fz = p.z - cell.z;
    let u = mx_fade(fx);
    let v = mx_fade(fy);
    let w = mx_fade(fz);
    let result = mx_trilerp(
        mx_gradient_cell(mx_hash_cell(X, Y, Z), fx, fy, fz),
        mx_gradient_cell(mx_hash_cell(X + 1, Y, Z), fx - 1.0, fy, fz),
        mx_gradient_cell(mx_hash_cell(X, Y + 1, Z), fx, fy - 1.0, fz),
        mx_gradient_cell(mx_hash_cell(X + 1, Y + 1, Z), fx - 1.0, fy - 1.0, fz),
        mx_gradient_cell(mx_hash_cell(X, Y, Z + 1), fx, fy, fz - 1.0),
        mx_gradient_cell(mx_hash_cell(X + 1, Y, Z + 1), fx - 1.0, fy, fz - 1.0),
        mx_gradient_cell(mx_hash_cell(X, Y + 1, Z + 1), fx, fy - 1.0, fz - 1.0),
        mx_gradient_cell(mx_hash_cell(X + 1, Y + 1, Z + 1), fx - 1.0, fy - 1.0, fz - 1.0),
        u, v, w,
    );
    return 0.9820 * result;
}


