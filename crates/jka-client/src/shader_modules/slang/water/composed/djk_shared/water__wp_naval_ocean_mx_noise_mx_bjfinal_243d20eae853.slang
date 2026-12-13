
uint wp_naval_ocean_mx_noise_mx_bjfinal(uint a_in, uint b_in, uint c_in) {
    var a = a_in;
    var b = b_in;
    var c = c_in;
    c ^= b;
    c -= wp_naval_ocean_mx_noise_mx_rotl(b, 14u);
    a ^= c;
    a -= wp_naval_ocean_mx_noise_mx_rotl(c, 11u);
    b ^= a;
    b -= wp_naval_ocean_mx_noise_mx_rotl(a, 25u);
    c ^= b;
    c -= wp_naval_ocean_mx_noise_mx_rotl(b, 16u);
    a ^= c;
    a -= wp_naval_ocean_mx_noise_mx_rotl(c, 4u);
    b ^= a;
    b -= wp_naval_ocean_mx_noise_mx_rotl(a, 14u);
    c ^= b;
    c -= wp_naval_ocean_mx_noise_mx_rotl(b, 24u);
    return c;
}

uint wp_naval_ocean_mx_noise_mx_hash_cell(int x, int y, int z) {
    
    let seed = 0xdeadbeefu + (3u << 2u) + 13u;
    return wp_naval_ocean_mx_noise_mx_bjfinal(seed + uint(x), seed + uint(y), seed + uint(z));
}

float wp_naval_ocean_mx_noise_mx_negate_if(float value, bool b) {
    return select(b, -value, value);
}

float wp_naval_ocean_mx_noise_mx_gradient_cell(uint hash, float x, float y, float z) {
    let h = hash & 15u;
    let u = select(h < 8u, x, y);
    let v = select(h < 4u, y, select(h == 12u || h == 14u, x, z));
    return wp_naval_ocean_mx_noise_mx_negate_if(u, (h & 1u) != 0u) + wp_naval_ocean_mx_noise_mx_negate_if(v, (h & 2u) != 0u);
}

float wp_naval_ocean_mx_noise_mx_fade(float t) {
    return t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
}

float wp_naval_ocean_mx_noise_mx_trilerp(float va, float vb, float vc, float vd, float ve, float vf, float vg, float vh, float s, float t, float r) {
    let si = 1.0 - s;
    let ti = 1.0 - t;
    let ri = 1.0 - r;
    return ri * (ti * (va * si + vb * s) + t * (vc * si + vd * s)) + r * (ti * (ve * si + vf * s) + t * (vg * si + vh * s));
}


float wp_naval_ocean_mx_noise_mx_noise_float(float3 p) {
    let cell = floor(p);
    let X = int(cell.x);
    let Y = int(cell.y);
    let Z = int(cell.z);
    let fx = p.x - cell.x;
    let fy = p.y - cell.y;
    let fz = p.z - cell.z;
    let u = wp_naval_ocean_mx_noise_mx_fade(fx);
    let v = wp_naval_ocean_mx_noise_mx_fade(fy);
    let w = wp_naval_ocean_mx_noise_mx_fade(fz);
    let result = wp_naval_ocean_mx_noise_mx_trilerp(
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y, Z), fx, fy, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y, Z), fx - 1.0, fy, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y + 1, Z), fx, fy - 1.0, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y + 1, Z), fx - 1.0, fy - 1.0, fz),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y, Z + 1), fx, fy, fz - 1.0),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y, Z + 1), fx - 1.0, fy, fz - 1.0),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X, Y + 1, Z + 1), fx, fy - 1.0, fz - 1.0),
        wp_naval_ocean_mx_noise_mx_gradient_cell(wp_naval_ocean_mx_noise_mx_hash_cell(X + 1, Y + 1, Z + 1), fx - 1.0, fy - 1.0, fz - 1.0),
        u, v, w,
    );
    return 0.9820 * result;
}

















static const float wp_naval_ocean_wake_TILES = 8.0;
