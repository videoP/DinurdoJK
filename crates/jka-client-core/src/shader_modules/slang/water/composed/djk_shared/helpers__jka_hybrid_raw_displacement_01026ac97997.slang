
float3 jka_hybrid_raw_displacement(float2 grid, float spacing) {
    var base = float3(0.0);
    if (jka_hybrid.motion_mix.z > 0.0) {
        base = wp_naval_ocean_waves_displacement(grid, spacing) * jka_hybrid.motion_mix.z;
    }
    let a = jka_hybrid.direction_wave.w * wp_naval_ocean_waves_shore_at(grid).scales.w;
    if (a <= 0.0) { return base; }
    let phase = dot(grid, jka_hybrid.direction_wave.xy) * jka_hybrid.direction_wave.z
        - jka_hybrid.motion_mix.x * jka_hybrid.motion_mix.w;
    let horizontal = a * jka_hybrid.motion_mix.y * cos(phase);
    return base + float3(jka_hybrid.direction_wave.x * horizontal,
        a * sin(phase), jka_hybrid.direction_wave.y * horizontal);
}

float jka_hybrid_crest_scale() {
    return jka_crest_scale(jka_hybrid.direction_wave, jka_hybrid.motion_mix, jka_hybrid.breaker.x);
}

float3 jka_hybrid_displacement(float2 grid, float spacing) {
    let raw = jka_hybrid_raw_displacement(grid, spacing);
    let scale = jka_hybrid_crest_scale();
    let player = jka_player_interaction(grid);
    return raw * float3(scale, 1.0, scale)
        + float3(0.0, player.x / jka_boundary.scale.x, 0.0);
}



float3 jka_hybrid_parent_displacement(float2 grid, float spacing) {
    if (jka_hybrid.breaker.x > 0.5) { return jka_hybrid_displacement(grid, spacing); }
    let player = jka_player_interaction(grid);
    return wp_naval_ocean_waves_displacement(grid, spacing)
        + float3(0.0, player.x / jka_boundary.scale.x, 0.0);
}

float3 jka_hybrid_strain(float2 grid) {
    let a = jka_hybrid.direction_wave.w * wp_naval_ocean_waves_shore_at(grid).scales.w;
    let direction = jka_hybrid.direction_wave.xy;
    let phase = dot(grid, direction) * jka_hybrid.direction_wave.z
        - jka_hybrid.motion_mix.x * jka_hybrid.motion_mix.w;
    let rate = -a * jka_hybrid.motion_mix.y * jka_hybrid.direction_wave.z * sin(phase);
    return float3(direction.x * direction.x, direction.y * direction.y, direction.x * direction.y) * rate;
}

float2 jka_hybrid_slope(float2 grid) {
    let a = jka_hybrid.direction_wave.w * wp_naval_ocean_waves_shore_at(grid).scales.w;
    if (a <= 0.0) { return float2(0.0); }
    let phase = dot(grid, jka_hybrid.direction_wave.xy) * jka_hybrid.direction_wave.z
        - jka_hybrid.motion_mix.x * jka_hybrid.motion_mix.w;
    return jka_hybrid.direction_wave.xy * (a * jka_hybrid.direction_wave.z * cos(phase));
}
