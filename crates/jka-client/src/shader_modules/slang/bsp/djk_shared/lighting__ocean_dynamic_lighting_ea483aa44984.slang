float3 ocean_dynamic_lighting(VertexOut input, float3 n, float3 view_dir, float3 albedo, float roughness) {
    if (!(ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return float3(0.0);
    }
    let cluster = cluster_for_fragment(input);
    var illumination = float3(0.0);
    let f0 = float3(0.02);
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
        if (!direct_light_source_enabled(light)) {
            break;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light >= radius || distance_to_light <= 0.0001) {
            break;
        }
        let l = delta / distance_to_light;
        let ndotl = max(dot(n, l), 0.0);
        let h = normalize(view_dir + l);
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if (!q3map_fast_contribution_visible(light_scalar)) {
                break;
            }
            rt_candidate_0 += albedo
                * light.color_intensity.rgb
                * light_scalar
                * emitter_visibility(light, l)
                * rt_ris_candidate_shadow_rgb(light, input.world_position, n);
            break;
        }
        if (ndotl <= 0.0) {
            break;
        }
        let attenuation = local_light_attenuation(light, distance_to_light);
        let radiance = light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emitter_visibility(light, l)
            * rt_ris_candidate_shadow_rgb(light, input.world_position, n)
            * local_light_surface_scale(light);
        let ndf = distribution_ggx(n, h, roughness);
        let g = geometry_smith(n, view_dir, l, roughness);
        let f = fresnel_schlick(max(dot(h, view_dir), 0.0), f0);
        let ndotv = max(dot(n, view_dir), 1e-4);
        let specular = (ndf * g / max(4.0 * ndotv * ndotl, 1e-4)) * f;
        let diffuse = (float3(1.0) - f) * albedo / 3.14159265359;
        rt_candidate_0 += (diffuse + specular) * radiance * ndotl;
     break; }
            if (!ENABLE_RAY_TRACED_SHADOWS || rt_source.shadow.w < 0.5) { illumination += rt_candidate_0; } else { rt_ris_update(rt_reservoir, rt_light, rt_candidate_0, float3(0.0), rt_rng); }
            let rt_last = i + 1u == min(cluster.count, 64u) && rt_sample_index + 1u == rt_count;
            if (rt_reservoir.count >= rt_ray_rate() || rt_last) {
                if (rt_reservoir.selected_target_function > 0.0) {
                    let rt_visibility = rt_local_shadow_rgb(rt_reservoir.light, input.world_position, n) * rt_ris_unbiased_weight(rt_reservoir);
                    illumination += rt_reservoir.contribution * rt_visibility;
                }
                rt_reservoir.count = 0u;
                rt_reservoir.weight_sum = 0.0;
                rt_reservoir.selected_target_function = 0.0;
            }
        }
    }
    return illumination;
}
