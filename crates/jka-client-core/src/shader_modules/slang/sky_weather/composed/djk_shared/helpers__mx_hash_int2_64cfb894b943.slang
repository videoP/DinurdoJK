
uint mx_hash_int2(int x, int y) {
    let start = 0xdeadbeefu + (2u << 2u) + 13u;
    return mx_bjfinal(start + uint(x), start + uint(y), start);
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
