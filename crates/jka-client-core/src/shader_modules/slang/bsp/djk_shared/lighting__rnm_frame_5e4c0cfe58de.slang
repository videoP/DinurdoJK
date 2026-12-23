

float3x3 rnm_frame(float3 n) {
let reference = djk_select(float3(0.0, 0.0, 1.0), float3(1.0, 0.0, 0.0), abs(n.z) > 0.9);
    let t = normalize(cross(reference, n));
    return float3x3(t, cross(n, t), n);
}
