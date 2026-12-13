

float wp_naval_ocean_foam_foam_opacity(float coverage, float pattern, float blur, float edge) {
    let share = clamp(coverage, 0.0, 1.0);
    let threshold = lerp(1.0 + edge, -edge, share);
    return lerp(smoothstep(threshold - edge, threshold + edge, pattern), share, blur);
}


float wp_naval_ocean_foam_foam_share(float coverage, float pattern, float blur, float edge) {
    let share = clamp(coverage, 0.0, 1.0);
    let threshold = 1.0 - share;
    let width = max(min(edge, min(share, threshold)), 1e-4);
    return lerp(smoothstep(threshold - width, threshold + width, pattern), share, blur) * smoothstep(0.0, 1e-3, share);
}

float wp_naval_ocean_foam_swayed(float amount, float4 pattern, float blur) {
    let sway = lerp(0.6, 1.4, pattern.g) * lerp(0.55, 1.45, pattern.a);
    return amount * lerp(sway, 1.0, blur);
}




static const float3 wp_naval_ocean_foam_TEAR_CELLS = float3(9.0, 3.7, 1.5);
static const float3 wp_naval_ocean_foam_TEAR_WEIGHTS = float3(0.5, 0.32, 0.18);
