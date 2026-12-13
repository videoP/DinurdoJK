



float3 jka_fast_sun(float3 up, float3 view, float3 light, float3 radiance, float alpha) {
    let half_vector = normalize(light + view + float3(0.0, 1e-6, 0.0));
    let nv = max(dot(up, view), 0.00002);
    let nl = max(dot(up, light), 0.00002);
    let nh = max(dot(up, half_vector), 0.0);
    let a2 = alpha * alpha;
    let denominator = nh * nh * (a2 - 1.0) + 1.0;
    let distribution = a2 / max(3.14159265359 * denominator * denominator, 1e-6);
    let visibility = 2.0 * nl / max(nl * sqrt(a2 + (1.0 - a2) * nv * nv)
        + nv * sqrt(a2 + (1.0 - a2) * nl * nl), 1e-5);
    let fresnel = 0.02 + 0.98 * pow(1.0 - nv, 5.0);
    
    
    return radiance * (fresnel * distribution * visibility * 0.25 * nv / (nv + 0.025));
}
