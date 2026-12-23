
float2 henyey_greenstein(float2 g, float cos_theta) {
    let g2 = g * g;
    return RECIPROCAL_PI4 * ((1.0 - g2) / max(float2(1e-7), pow(1.0 + g2 - 2.0 * g * cos_theta, float2(1.5))));
}
