// WP04 translated source fragment: crates/blue-water-gpu/src/hybrid_gerstner.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.

struct JkaHybridSwell {
    float4 direction_wave;
    float4 motion_mix;
    float4 breaker;
};[[vk::binding(17, 1)]] ConstantBuffer<JkaHybridSwell> jka_hybrid : register(b17, space1);




struct JkaInteractionDomain {
    float4 region;
    float4 bounds;
    float4 controls;
    float4 identity;
};struct JkaInteractionDomains {
    JkaInteractionDomain domains[4];
};[[vk::binding(23, 1)]] Texture2DArray<float4> jka_interaction_field : register(t23, space1);
[[vk::binding(24, 1)]] ConstantBuffer<JkaInteractionDomains> jka_interactions : register(b24, space1);

float3 jka_player_interaction(float2 grid) {
    if (jka_interactions.domains[0].controls.w < 0.5) { return float3(0.0); }
    let pos = grid * jka_boundary.scale.x;
    for (var i = 0u; i < 4u; i++) {
        let domain = jka_interactions.domains[i];
        if (domain.controls.x < 0.5
            || abs(domain.region.w - jka_boundary.sky_plane.x) > 0.5
            || any(abs(domain.bounds - jka_boundary.bounds) > float4(0.1))) { continue; }
        let uv = (pos - domain.region.xy) * domain.region.z;
        if (any(uv < float2(0.0)) || any(uv > float2(1.0))) { return float3(0.0); }
        return wp_sample_level(jka_interaction_field, wake_sampler, uv, int(i), 0.0).xyz
            * domain.controls.z;
    }
    return float3(0.0);
}

float3 jka_hybrid_raw_displacement(float2 grid, float spacing) {
    var base = float3(0.0);
    if (jka_hybrid.motion_mix.z > 0.0) {
        base = displacement(grid, spacing) * jka_hybrid.motion_mix.z;
    }
    let a = jka_hybrid.direction_wave.w * jka_coastal_waves::shore_at(grid).scales.w;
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
    return displacement(grid, spacing)
        + float3(0.0, player.x / jka_boundary.scale.x, 0.0);
}

float3 jka_hybrid_strain(float2 grid) {
    let a = jka_hybrid.direction_wave.w * jka_coastal_waves::shore_at(grid).scales.w;
    let direction = jka_hybrid.direction_wave.xy;
    let phase = dot(grid, direction) * jka_hybrid.direction_wave.z
        - jka_hybrid.motion_mix.x * jka_hybrid.motion_mix.w;
    let rate = -a * jka_hybrid.motion_mix.y * jka_hybrid.direction_wave.z * sin(phase);
    return float3(direction.x * direction.x, direction.y * direction.y, direction.x * direction.y) * rate;
}

float2 jka_hybrid_slope(float2 grid) {
    let a = jka_hybrid.direction_wave.w * jka_coastal_waves::shore_at(grid).scales.w;
    if (a <= 0.0) { return float2(0.0); }
    let phase = dot(grid, jka_hybrid.direction_wave.xy) * jka_hybrid.direction_wave.z
        - jka_hybrid.motion_mix.x * jka_hybrid.motion_mix.w;
    return jka_hybrid.direction_wave.xy * (a * jka_hybrid.direction_wave.z * cos(phase));
}


