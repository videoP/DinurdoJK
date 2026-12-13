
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
        return wp_sample_level(jka_interaction_field, wp_naval_ocean_wake_wake_sampler, uv, int(i), 0.0).xyz
            * domain.controls.z;
    }
    return float3(0.0);
}
