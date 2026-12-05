// WP04 translated source fragment: DinurdoJK-ninja/src/river_inputs.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.







float ninja_river_activity(float speed_cm_s, float still_cm_s, float full_cm_s) {
    return smoothstep(still_cm_s, full_cm_s, speed_cm_s);
}
float2 ninja_spline_source(float2 velocity, float weight, float activity) {
    let speed = length(velocity);
    if (speed > 0.0) {
        return (velocity / speed) * (0.1 * weight * activity);
    }
    return float2(0.0);
}


