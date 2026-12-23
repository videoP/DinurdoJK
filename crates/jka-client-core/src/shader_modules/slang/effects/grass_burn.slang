// Phase 5: equations ported from supplied glsl/grass.cfg; host ABI retained.
float grass_burn_delta(uint now, uint start_tick) {
    let dt = (now + 65536u - start_tick) & 65535u;
    return float(int(dt) - djk_select(0, 65536, dt >= 32768u)) * 16.0;
}
float2 grass_burn_sample(int2 cell, uint now) {
    let state = wp_load(grass_burn_field, cell, 0).xy;
    if ((state.y & 65535u) == 0u) { return float2(0.0); }
    let age = grass_burn_delta(now, state.x & 65535u);
    let recovery_age = grass_burn_delta(now, state.x >> 16u);
    if (age < 0.0 || recovery_age > 15016.0) { return float2(0.0); }
    let ignition = clamp(age / 150.0, 0.0, 1.0);
    let glowphase = clamp(age / 500.0, 0.0, 1.0);
    let recovery = clamp(recovery_age / 15000.0, 0.0, 1.0);
    let strength = (1.0 - recovery) * ignition * (float(state.y) / 65535.0);
    return float2(strength, strength * (1.0 - abs(2.0 * glowphase - 1.0)));
}
float2 grass_burn_state(float3 root) {
    if (!ENABLE_GRASS_BURN || grass.interaction_info.w < 0.5) { return float2(0.0); }
    let fieldcoord = (root.xz - grass.burn_params.xy) / grass.burn_params.z - float2(0.5);
    let size = int2(wp_dims(grass_burn_field));
    if (any(fieldcoord < float2(-0.5)) || any(fieldcoord >= float2(size) - float2(0.5))) { return float2(0.0); }
    let base = int2(floor(fieldcoord));
    let blend = frac(fieldcoord);
    // The window follows the player; its cells wrap (grass/burn.rs).
    let at = base + int2(round(grass.burn_params.xy / grass.burn_params.z));
    let wrap = size - int2(1);
    let now = uint(grass.burn_params.w);
    let a = grass_burn_sample(at & wrap, now);
    let b = grass_burn_sample((at + int2(1,0)) & wrap, now);
    let c = grass_burn_sample((at + int2(0,1)) & wrap, now);
    let d = grass_burn_sample((at + int2(1)) & wrap, now);
    return lerp(lerp(a,b,blend.x), lerp(c,d,blend.x), blend.y);
}
float3 grass_char_albedo(float3 albedo, float2 burn) {
    if (!ENABLE_GRASS_BURN) { return albedo; }
    // Upstream multiplies the material, rather than lerping to a flat char color.
    return albedo * lerp(float3(1.0), float3(0.0685, 0.03955, 0.03955), burn.x);
}
float3 grass_burn_emission(float2 burn, float height, float random) {
    if (!ENABLE_GRASS_BURN) { return float3(0.0); }
    // The source's animated burn mask texture is not in the GLSL archive.
    return float3(1.0, 0.0242, 0.0) * (burn.y * 6.0) * lerp(0.4, 1.0, random) * height;
}
