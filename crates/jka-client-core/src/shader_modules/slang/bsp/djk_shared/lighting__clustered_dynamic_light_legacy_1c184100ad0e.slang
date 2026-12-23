

LegacyDynamicLighting clustered_dynamic_light_legacy(VertexOut input, WeatherSurfaceResponse weather) {
LegacyDynamicLighting result = (LegacyDynamicLighting)0;
    result.diffuse_factor = float3(0.0);
    result.wet_specular = float3(0.0);
    if ((!(ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return result;
    }
    if (baked_local_receiver(input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001))) { return result; }
    let cluster = cluster_for_fragment(input);
    let normal = normalize(input.world_normal);
    let specular_normal = weather_reflection_normal(normal, weather);
    let view_direction = normalize(camera.camera_pos_time.xyz - input.world_position);
    for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        let already_baked=local_light_already_baked(light,input);
        if (already_baked && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001))) { continue; }
        if ((!direct_light_source_enabled(light))) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if ((distance_to_light >= radius || distance_to_light <= 0.0001)) {
            continue;
        }
        let light_direction = delta / distance_to_light;
        if ((quad_light(light))) {
            
            let form_factor = quad_light_form_factor(light, input.world_position, normal);
            if ((form_factor <= 0.0)) {
                continue;
            }
            let energy = light.color_intensity.rgb * quad_light_radiance(light, distance_to_light) * form_factor
                * local_light_shadow_rgb(light, input.world_position, normal);
            result.diffuse_factor += djk_select(energy, float3(0.0), already_baked);
            if ((ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001))) {
                result.wet_specular += energy
                    * weather_light_specular(specular_normal, view_direction, light_direction, weather);
            }
            continue;
        }
        let ndotl = max(dot(normal, light_direction), 0.0);
        let emission_visibility = emitter_visibility(light, light_direction);
        
        
        if ((emission_visibility <= 0.0)) {
            continue;
        }
        var energy = float3(0.0);
        if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if ((!q3map_fast_contribution_visible(light_scalar))) {
                continue;
            }
            let shadow_visibility = local_light_shadow_rgb(light, input.world_position, normal);
            energy = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            result.diffuse_factor += energy;
        } else {
            
            
            if ((ndotl <= 0.0)) {
                continue;
            }
            let shadow_visibility = local_light_shadow_rgb(light, input.world_position, normal);
            let attenuation = local_light_attenuation(light, distance_to_light);
            energy = light.color_intensity.rgb
                * light.color_intensity.a
                * attenuation
                * emission_visibility
                * shadow_visibility;
            result.diffuse_factor += djk_select(energy * ndotl * local_light_surface_scale(light),float3(0.0),already_baked);
        }
        if ((ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001) && ndotl > 0.0)) {
            result.wet_specular += energy
                * weather_light_specular(specular_normal, view_direction, light_direction, weather);
        }
    }
    return result;
}


float distribution_ggx(float3 n, float3 h, float roughness) {
let a = roughness * roughness;
    let a2 = a * a;
    let ndoth = max(dot(n, h), 0.0);
    let ndoth2 = ndoth * ndoth;
    let denominator = ndoth2 * (a2 - 1.0) + 1.0;
    return a2 / max(3.14159265359 * denominator * denominator, 1e-5);
}
