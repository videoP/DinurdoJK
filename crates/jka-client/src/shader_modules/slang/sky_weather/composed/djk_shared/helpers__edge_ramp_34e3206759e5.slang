
float edge_ramp(float2 opacity) {
    let span = opacity.y - opacity.x;
    if (span < 1e-3) {
        return clamp(0.5 * (opacity.x + opacity.y) / EDGE_DEPTH, 0.0, 1.0);
    }

    let below = min(opacity, float2(EDGE_DEPTH));
    let integral = below * below / (2.0 * EDGE_DEPTH) + max(opacity - EDGE_DEPTH, float2(0.0));
    return clamp((integral.y - integral.x) / span, 0.0, 1.0);
}
