// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
float4 rt_model_color(VertexOut input, float4 tex) {
    let base = lit_color(input.normal, input.world_position, tex) * input.color;
    if (camera.render_flags.x != 0u || lighting_settings.values.x == 0u || lighting_settings.values.y == 0u) {
        return base;
    }
    let normal = input.normal * rsqrt(max(dot(input.normal, input.normal), 1e-12));
    let cluster = cluster_for_fragment(input);
    var irradiance = float3(0.0);
    RtRisReservoir rt_reservoir = (RtRisReservoir)0;
    var rt_rng = rt_emitter_seed(input) ^ 0x6A09E667u;
    for (uint i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let rt_source = dynamic_lights[cluster.indices[i]];
        let rt_count = rt_local_sample_count(rt_source);
        let rt_seed = rt_emitter_seed(input);
        for (uint rt_sample_index = 0u; rt_sample_index < rt_count; rt_sample_index += 1u) {
            let rt_light = rt_sample_local_emitter_seed(rt_source, input, cluster.indices[i], rt_sample_index, rt_count, rt_seed);
            var rt_candidate_0 = float3(0.0);
            var rt_candidate_1 = float3(0.0);
            while (true) { 
        let light = rt_light;
        let delta = light.position_radius.xyz - input.world_position;
        let distance_squared = dot(delta, delta);
        let radius = max(light.position_radius.w, 0.0);
        if (distance_squared <= 1e-8 || distance_squared >= radius * radius) { break; }
        let distance_to_light = sqrt(distance_squared);
        let direction = delta / distance_to_light;
        let ndotl = max(dot(normal, direction), 0.0);
        var scalar = light.color_intensity.a * local_light_attenuation(light, distance_to_light)
            * ndotl * local_light_surface_scale(light);
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            scalar = q3map_light_scalar(light, distance_to_light, q3map_surface_angle(light, ndotl));
            if (!q3map_fast_contribution_visible(scalar)) { break; }
        }
        scalar *= emitter_visibility(light, direction);
        if (scalar <= 0.0) { break; }
        rt_candidate_0 += light.color_intensity.rgb * scalar
            * rt_ris_candidate_shadow_rgb(light, input.world_position, normal);
     break; }
            if (!ENABLE_RAY_TRACED_SHADOWS || rt_source.shadow.w < 0.5) { irradiance += rt_candidate_0; } else { rt_ris_update(rt_reservoir, rt_light, rt_candidate_0, float3(0.0), rt_rng); }
            let rt_last = i + 1u == min(cluster.count, 64u) && rt_sample_index + 1u == rt_count;
            if (rt_reservoir.count >= rt_ray_rate() || rt_last) {
                if (rt_reservoir.selected_target_function > 0.0) {
                    let rt_visibility = rt_local_shadow_rgb(rt_reservoir.light, input.world_position, normal) * rt_ris_unbiased_weight(rt_reservoir);
                    irradiance += rt_reservoir.contribution * rt_visibility;
                }
                rt_reservoir.count = 0u;
                rt_reservoir.weight_sum = 0.0;
                rt_reservoir.selected_target_function = 0.0;
            }
        }
    }
    return float4(base.rgb + tex.rgb * input.raw_color.rgb * irradiance, base.a);
}
