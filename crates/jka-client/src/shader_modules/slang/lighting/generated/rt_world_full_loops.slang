// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
float3 runtime_dynamic_light_debug(VertexOut input) {
    if (camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return float3(0.0);
    }

    var result = float3(0.0);
    if (ENABLE_VERTEX_DLIGHTS) {
        result += input.vertex_dlight;
    }

    let cluster_sources = ENABLE_AREA_LIGHTS
        || (!ENABLE_VERTEX_DLIGHTS && !ENABLE_LEGACY_DLIGHTS
            && (ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS));
    if (!cluster_sources) {
        return result;
    }

    let cluster = cluster_for_fragment(input);
    let normal = normalize(input.world_normal);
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
        let is_area = light.emitter.w >= 0.5 && light.emitter.w < 2.5;

        let debug_source = select(ENABLE_VERTEX_DLIGHTS || ENABLE_LEGACY_DLIGHTS, is_area, true);
        if (!debug_source || !direct_light_source_enabled(light)) {
            break;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light <= 0.0001 || distance_to_light >= radius) {
            break;
        }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        if (ndotl <= 0.0) {
            break;
        }
        let emission = emitter_visibility(light, light_direction);
        if (emission <= 0.0) {
            break;
        }
        let shadow = rt_ris_candidate_shadow_rgb(light, input.world_position, normal);
        let attenuation = local_light_attenuation(light, distance_to_light);
        rt_candidate_0 += light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emission
            * shadow
            * ndotl
            * local_light_surface_scale(light);
     break; }
            if (!ENABLE_RAY_TRACED_SHADOWS || rt_source.shadow.w < 0.5) { result += rt_candidate_0; } else { rt_ris_update(rt_reservoir, rt_light, rt_candidate_0, float3(0.0), rt_rng); }
            let rt_last = i + 1u == min(cluster.count, 64u) && rt_sample_index + 1u == rt_count;
            if (rt_reservoir.count >= rt_ray_rate() || rt_last) {
                if (rt_reservoir.selected_target_function > 0.0) {
                    let rt_visibility = rt_local_shadow_rgb(rt_reservoir.light, input.world_position, normal) * rt_ris_unbiased_weight(rt_reservoir);
                    result += rt_reservoir.contribution * rt_visibility;
                }
                rt_reservoir.count = 0u;
                rt_reservoir.weight_sum = 0.0;
                rt_reservoir.selected_target_function = 0.0;
            }
        }
    }
    return result;
}
LegacyDynamicLighting clustered_dynamic_light_legacy(VertexOut input, WeatherSurfaceResponse weather) {
    LegacyDynamicLighting result = (LegacyDynamicLighting)0;
    result.diffuse_factor = float3(0.0);
    result.wet_specular = float3(0.0);
    if (!(ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return result;
    }
    if (baked_local_receiver(input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001))) { return result; }
    let cluster = cluster_for_fragment(input);
    let normal = normalize(input.world_normal);
    let specular_normal = weather_reflection_normal(normal, weather);
    let view_direction = normalize(camera.camera_pos_time.xyz - input.world_position);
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
        let already_baked=local_light_already_baked(light,input);
        if (already_baked && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001))) { break; }
        if (!direct_light_source_enabled(light)) {
            break;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light >= radius || distance_to_light <= 0.0001) {
            break;
        }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        let emission_visibility = emitter_visibility(light, light_direction);
        let shadow_visibility = rt_ris_candidate_shadow_rgb(light, input.world_position, normal);
        var energy = float3(0.0);
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if (!q3map_fast_contribution_visible(light_scalar)) {
                break;
            }
            energy = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            rt_candidate_0 += energy;
        } else {
            let attenuation = local_light_attenuation(light, distance_to_light);
            energy = light.color_intensity.rgb
                * light.color_intensity.a
                * attenuation
                * emission_visibility
                * shadow_visibility;
            rt_candidate_0 += select(already_baked, float3(0.0), energy * ndotl * local_light_surface_scale(light));
        }
        if (ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001) && ndotl > 0.0) {
            rt_candidate_1 += energy
                * weather_light_specular(specular_normal, view_direction, light_direction, weather);
        }
     break; }
            if (!ENABLE_RAY_TRACED_SHADOWS || rt_source.shadow.w < 0.5) { result.diffuse_factor += rt_candidate_0;
result.wet_specular += rt_candidate_1; } else { rt_ris_update(rt_reservoir, rt_light, rt_candidate_0, rt_candidate_1, rt_rng); }
            let rt_last = i + 1u == min(cluster.count, 64u) && rt_sample_index + 1u == rt_count;
            if (rt_reservoir.count >= rt_ray_rate() || rt_last) {
                if (rt_reservoir.selected_target_function > 0.0) {
                    let rt_visibility = rt_local_shadow_rgb(rt_reservoir.light, input.world_position, normal) * rt_ris_unbiased_weight(rt_reservoir);
                    result.diffuse_factor += rt_reservoir.contribution * rt_visibility;
result.wet_specular += rt_reservoir.specular * rt_visibility;
                }
                rt_reservoir.count = 0u;
                rt_reservoir.weight_sum = 0.0;
                rt_reservoir.selected_target_function = 0.0;
            }
        }
    }
    return result;
}
float3 clustered_dynamic_light_pbr(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
    if (!(ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return float3(0.0);
    }
    if (baked_local_receiver(input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !dynamic_light_debug_enabled()) {
        return float3(0.0);
    }
    let cluster = cluster_for_fragment(input);
    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    let n = surface.n;
    let v = surface.v;
    var illumination = float3(0.0);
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
        if (local_light_already_baked(light,input)) { break; }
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
        let h = normalize(v + l);
        let ndotl = max(dot(n, l), 0.0);
        let emission_visibility = emitter_visibility(light, l);
        let shadow_visibility = rt_ris_candidate_shadow_rgb(light, input.world_position, n);
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if (!q3map_fast_contribution_visible(light_scalar)) {
                break;
            }

            let radiance = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            rt_candidate_0 += albedo * radiance;
            break;
        }
        if (ndotl <= 0.0) {
            break;
        }
        let attenuation = local_light_attenuation(light, distance_to_light);
        let radiance = light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emission_visibility
            * shadow_visibility
            * local_light_surface_scale(light);
        rt_candidate_0 += evaluate_clustered_pbr_value(surface, h, l, albedo,
            radiance, ndotl, local_light_already_baked(light,input));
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
float3 ocean_dynamic_lighting(VertexOut input, float3 n, float3 view_dir, float3 albedo, float roughness) {
    if (!(ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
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
