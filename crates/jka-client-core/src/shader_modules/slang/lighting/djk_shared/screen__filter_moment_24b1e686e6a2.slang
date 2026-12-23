

float2 filter_moment(uint id, float2 pixel) {
let texel = pixel - 0.5;
    let lo = uint2(floor(texel));
    let hi = min(lo + uint2(1), uint2(MOMENT_RES - 1u));
    let f = frac(texel);
    let a = lerp(load_moment(id, lo.y * MOMENT_RES + lo.x), load_moment(id, lo.y * MOMENT_RES + hi.x), f.x);
    let b = lerp(load_moment(id, hi.y * MOMENT_RES + lo.x), load_moment(id, hi.y * MOMENT_RES + hi.x), f.x);
    return lerp(a, b, f.y);
}
