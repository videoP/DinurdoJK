

float snowflow_hash21(float2 p) {
var p3 = frac(float3(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return frac((p3.x + p3.y) * p3.z);
}


float2 snowflow_grad2(float2 i) {
let a = snowflow_hash21(i) * 6.28318530718;
    return float2(cos(a), sin(a));
}


float snowflow_noise2(float2 p) {
let i = floor(p);
    let f = p - i;
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let ga = snowflow_grad2(i + float2(0.0, 0.0));
    let gb = snowflow_grad2(i + float2(1.0, 0.0));
    let gc = snowflow_grad2(i + float2(0.0, 1.0));
    let gd = snowflow_grad2(i + float2(1.0, 1.0));
    let va = dot(ga, f - float2(0.0, 0.0));
    let vb = dot(gb, f - float2(1.0, 0.0));
    let vc = dot(gc, f - float2(0.0, 1.0));
    let vd = dot(gd, f - float2(1.0, 1.0));
    return va + (vb - va) * u.x + (vc - va) * u.y
        + (va - vb - vc + vd) * u.x * u.y;
}
