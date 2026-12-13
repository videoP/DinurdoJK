
float smith_lambda(float cosine) {
    let c = clamp(cosine, 1e-4, 1.0);
    let a = c / sqrt(SEA_SLOPE_VARIANCE * max(1.0 - c * c, 1e-8));
    if (a >= 1.6) {
        return 0.0;
    }
    return (1.0 - 1.259 * a + 0.396 * a * a) / (3.535 * a + 2.181 * a * a);
}

float glitter(float3 view, float3 toward) {
    let half = normalize(view + toward);
    let c = max(half.y, 1e-4);
    let c2 = c * c;
    let d = exp(-(1.0 - c2) / (c2 * SEA_SLOPE_VARIANCE)) / (naval_sky_common_PI * SEA_SLOPE_VARIANCE * c2 * c2);
    let g = 1.0 / (1.0 + smith_lambda(view.y) + smith_lambda(toward.y));
    return schlick(dot(view, half)) * d * g / (4.0 * max(view.y, 1e-4));
}
