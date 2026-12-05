// WP04 translated source fragment: crates/jka-client/src/shader_modules/lighting/dynamic.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




float local_light_surface_scale(PointLight light) {
    if (light.shadow.y < 0.0) {
        return 0.318309886; 
    }
    if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
        return 1.0;
    }
    if (ENABLE_CLUSTERED_LITE_DLIGHTS && light.shadow.w >= 0.5) {
        return 2.20;
    }
    return 0.35;
}

float3 transient_vertex_dlight(float3 world_position, float3 world_normal) {
    if (!ENABLE_VERTEX_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return float3(0.0);
    }
    let start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let end = min(lighting_settings.values.y, start + 32u);
    let normal = normalize(world_normal);
    var result = float3(0.0);
    for (var i = start; i < end; i += 1u) {
        let light = dynamic_lights[i];
        if (light.shadow.w < 0.5) { continue; }
        let delta = light.position_radius.xyz - world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light <= 0.0001 || distance_to_light >= radius) { continue; }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        if (ndotl <= 0.0) { continue; }
        let emission_visibility = emitter_visibility(light, light_direction);
        if (emission_visibility <= 0.0) { continue; }
        if (light.shadow.y < 0.0) {
            result += light.color_intensity.rgb * light.color_intensity.a
                * local_light_attenuation(light, distance_to_light) * ndotl * local_light_surface_scale(light);
            continue;
        }
        let falloff = max(1.0 - distance_to_light / radius, 0.0);
        result += light.color_intensity.rgb * light.color_intensity.a
            * (falloff * falloff) * ndotl * emission_visibility * 2.20;
    }
    return result;
}



ClusterRecord cluster_for_fragment(VertexOut wp_input) {
    let width = max(lighting_settings.values.z, 1u);
    let height = max(lighting_settings.values.w, 1u);
    let tile_x = min(uint(wp_input.clip_position.x / float(width) * float(CLUSTER_X)), CLUSTER_X - 1u);
    let tile_y = min(uint(wp_input.clip_position.y / float(height) * float(CLUSTER_Y)), CLUSTER_Y - 1u);
    let depth = max(distance(camera.camera_pos_time.xyz, wp_input.world_position), CLUSTER_NEAR);
    let z_fraction = clamp(
        log(depth / CLUSTER_NEAR) / log(CLUSTER_FAR / CLUSTER_NEAR),
        0.0,
        0.999999
    );
    let slice = min(uint(z_fraction * float(CLUSTER_Z)), CLUSTER_Z - 1u);
    let cluster_index = slice * CLUSTER_X * CLUSTER_Y + tile_y * CLUSTER_X + tile_x;
    return light_clusters[cluster_index];
}



bool direct_light_source_enabled(PointLight light) {
    if (light.shape.w < -0.5) {return false;}
    if (light.shape.w > 0.5) { return true; }
    let is_area_light = light.emitter.w >= 0.5 && light.emitter.w < 2.5;
    if (is_area_light) {
        return ENABLE_AREA_LIGHTS;
    }
    if (ENABLE_POINT_LIGHTS) {
        
        
        if (ENABLE_MAP_LIGHT_SIMULATION
            && (ENABLE_LEGACY_DLIGHTS || ENABLE_VERTEX_DLIGHTS)
            && light.shadow.w >= 0.5) {
            return false;
        }
        return true;
    }
    if (ENABLE_CLUSTERED_LITE_DLIGHTS) {
        return light.shadow.w >= 0.5;
    }
    return false;
}



bool dynamic_light_debug_enabled() {
    
    
    
    return (lighting_settings.feature_flags.z & 0x100u) != 0u;
}

float3 runtime_dynamic_light_debug(VertexOut wp_input) {
    if (camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return float3(0.0);
    }

    
    
    
    
    
    var result = float3(0.0);
    if (ENABLE_VERTEX_DLIGHTS) {
        result += wp_input.vertex_dlight;
    }

    let cluster_sources = ENABLE_AREA_LIGHTS
        || (!ENABLE_VERTEX_DLIGHTS && !ENABLE_LEGACY_DLIGHTS
            && (ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS));
    if (!cluster_sources) {
        return result;
    }

    let cluster = cluster_for_fragment(wp_input);
    let normal = normalize(wp_input.world_normal);
    for (var i = 0u; i < min(cluster.count, 32u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        let is_area = light.emitter.w >= 0.5 && light.emitter.w < 2.5;
        
        
        
        
        
        
        let debug_source = select(ENABLE_VERTEX_DLIGHTS || ENABLE_LEGACY_DLIGHTS, is_area, true);
        if (!debug_source || !direct_light_source_enabled(light)) {
            continue;
        }
        let delta = light.position_radius.xyz - wp_input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light <= 0.0001 || distance_to_light >= radius) {
            continue;
        }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        if (ndotl <= 0.0) {
            continue;
        }
        let emission = emitter_visibility(light, light_direction);
        if (emission <= 0.0) {
            continue;
        }
        let shadow = local_light_shadow_rgb(light, wp_input.world_position, normal);
        let attenuation = local_light_attenuation(light, distance_to_light);
        result += light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emission
            * shadow
            * ndotl
            * local_light_surface_scale(light);
    }
    return result;
}
LegacyDynamicLighting legacy_dynamic_light(VertexOut wp_input) {
    var result: LegacyDynamicLighting = (LegacyDynamicLighting)0;
    result.diffuse_factor = float3(0.0);
    result.wet_specular = float3(0.0);
    if (!ENABLE_LEGACY_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return result;
    }

    let transient_start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let transient_count = min(lighting_settings.values.y - transient_start, 32u);
    if (transient_count == 0u) { return result; }

    
    
    
    
    
    
    
    let dlight_bits = wp_input.legacy_dlight_bits;
    if (dlight_bits == 0u) { return result; }

    
    
    
    let dp_x = ddx(wp_input.world_position);
    let dp_y = ddy(wp_input.world_position);
    let plane_cross = cross(dp_x, dp_y);
    let plane_len_sq = dot(plane_cross, plane_cross);
    if (plane_len_sq < 1.0e-10) { return result; }
    var plane_normal = plane_cross * rsqrt(plane_len_sq);
    if (dot(plane_normal, wp_input.world_normal) < 0.0) {
        plane_normal = -plane_normal;
    }

    for (var bit = 0u; bit < transient_count; bit += 1u) {
        if ((dlight_bits & (1u << bit)) == 0u) { continue; }
        let light = dynamic_lights[transient_start + bit];
        if (light.shadow.w < 0.5) { continue; }

        let radius = max(light.position_radius.w, 1.0);
        let radius_sq = radius * radius;
        let delta = light.position_radius.xyz - wp_input.world_position;
        if (light.shadow.y < 0.0) {
            let distance = length(delta);
            if (distance > 1.0e-5) {
                let ndotl = max(dot(normalize(wp_input.world_normal), delta / distance), 0.0);
                result.diffuse_factor += light.color_intensity.rgb * light.color_intensity.a
                    * local_light_attenuation(light, distance) * ndotl * local_light_surface_scale(light);
            }
            continue;
        }
        let plane_distance = dot(plane_normal, delta);
        if (plane_distance <= 0.0 || plane_distance >= radius) { continue; }

        let projected_radius_sq = max(radius_sq - plane_distance * plane_distance, 1.0e-4);
        let planar_distance_sq = max(dot(delta, delta) - plane_distance * plane_distance, 0.0);
        let radial_sq = planar_distance_sq / projected_radius_sq;
        if (radial_sq >= 1.0) { continue; }
        let x = 1.0 - radial_sq;
        let blob = x * x * (3.0 - 2.0 * x);
        let plane_modulate = max(1.0 - (plane_distance * plane_distance) / radius_sq, 0.0);
        let distance_to_light = length(delta);
        if (distance_to_light <= 1.0e-5) { continue; }
        let emission_visibility = emitter_visibility(light, delta / distance_to_light);
        if (emission_visibility <= 0.0) { continue; }
        result.diffuse_factor += light.color_intensity.rgb
            * light.color_intensity.a
            * plane_modulate
            * blob
            * emission_visibility
            * 0.225;
    }
    return result;
}









float openjk_dlight_fallback_texel(int2 coord) {
    let x = float(clamp(coord.x, 0, 15));
    let y = float(clamp(coord.y, 0, 15));
    let dx = 7.5 - x;
    let dy = 7.5 - y;
    let distance_sq = max(dx * dx + dy * dy, 1.0e-6);
    var value = 4000.0 / distance_sq;
    if (value > 255.0) {
        value = 255.0;
    } else if (value < 75.0) {
        value = 0.0;
    }
    return value * (1.0 / 255.0);
}

float sample_openjk_dlight_fallback(float2 uv) {
    let clamped_uv = clamp(uv, float2(0.0), float2(1.0));
    
    
    
    let texel = clamped_uv * 16.0 - float2(0.5);
    let base = int2(int(floor(texel.x)), int(floor(texel.y)));
    let frac_part = frac(texel);
    let a = openjk_dlight_fallback_texel(base);
    let b = openjk_dlight_fallback_texel(base + int2(1, 0));
    let c = openjk_dlight_fallback_texel(base + int2(0, 1));
    let d = openjk_dlight_fallback_texel(base + int2(1, 1));
    return lerp(lerp(a, b, frac_part.x), lerp(c, d, frac_part.x), frac_part.y);
}

float3 openjk_projected_dlight_contribution(VertexOut wp_input) {
    if (!ENABLE_LEGACY_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return float3(0.0);
    }

    let transient_start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let transient_count = min(lighting_settings.values.y - transient_start, 32u);
    let dlight_bits = wp_input.legacy_dlight_bits;
    if (transient_count == 0u || dlight_bits == 0u) {
        return float3(0.0);
    }

    
    
    
    
    let dp_x = ddx(wp_input.world_position);
    let dp_y = ddy(wp_input.world_position);
    let plane_cross = cross(dp_x, dp_y);
    let plane_len_sq = dot(plane_cross, plane_cross);
    if (plane_len_sq < 1.0e-10) {
        return float3(0.0);
    }
    var plane_normal = plane_cross * rsqrt(plane_len_sq);
    if (dot(plane_normal, wp_input.world_normal) < 0.0) {
        plane_normal = -plane_normal;
    }

    
    
    
    
    let diffuse = base_texel_linear(wp_sample(base_texture, base_sampler, wp_input.uv)).rgb;
    var contribution = float3(0.0);

    for (var bit = 0u; bit < transient_count; bit += 1u) {
        if ((dlight_bits & (1u << bit)) == 0u) {
            continue;
        }
        let light = dynamic_lights[transient_start + bit];
        if (light.shadow.w < 0.5) {
            continue;
        }

        let radius = max(light.position_radius.w, 1.0);
        let radius_sq = radius * radius;
        let to_light = light.position_radius.xyz - wp_input.world_position;
        if (light.shadow.y < 0.0) {
            let distance = length(to_light);
            if (distance > 1.0e-5) {
                let ndotl = max(dot(normalize(wp_input.world_normal), to_light / distance), 0.0);
                contribution += diffuse * light.color_intensity.rgb * light.color_intensity.a
                    * local_light_attenuation(light, distance) * ndotl * local_light_surface_scale(light);
            }
            continue;
        }
        let plane_distance = dot(plane_normal, to_light);
        
        if (plane_distance <= 0.0 || plane_distance >= radius) {
            continue;
        }

        let projected_radius_sq = radius_sq - plane_distance * plane_distance;
        if (projected_radius_sq <= 1.0e-6) {
            continue;
        }
        let planar = to_light - plane_normal * plane_distance;
        let planar_distance = length(planar);
        let projected_radius = sqrt(projected_radius_sq);
        if (planar_distance >= projected_radius) {
            continue;
        }

        
        
        
        let projected_texel_radius = 0.5 * planar_distance / projected_radius;
        let dlight_image = sample_openjk_dlight_fallback(
            float2(0.5 + projected_texel_radius, 0.5)
        );
        if (dlight_image <= 0.0) {
            continue;
        }

        let plane_modulate = 1.0 - (plane_distance * plane_distance) / radius_sq;
        let distance_to_light = length(to_light);
        if (distance_to_light <= 1.0e-5) { continue; }
        let emission_visibility = emitter_visibility(light, to_light / distance_to_light);
        if (emission_visibility <= 0.0) { continue; }
        
        
        
        contribution += diffuse
            * light.color_intensity.rgb
            * light.color_intensity.a
            * plane_modulate
            * dlight_image
            * emission_visibility
            * 0.225;
    }
    return contribution;
}

LegacyDynamicLighting clustered_dynamic_light_legacy(VertexOut wp_input, WeatherSurfaceResponse weather) {
    var result: LegacyDynamicLighting = (LegacyDynamicLighting)0;
    result.diffuse_factor = float3(0.0);
    result.wet_specular = float3(0.0);
    if (!(ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return result;
    }
    if (baked_local_receiver(wp_input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001))) { return result; }
    let cluster = cluster_for_fragment(wp_input);
    let normal = normalize(wp_input.world_normal);
    let specular_normal = weather_reflection_normal(normal, weather);
    let view_direction = normalize(camera.camera_pos_time.xyz - wp_input.world_position);
    for (var i = 0u; i < min(cluster.count, 32u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        let already_baked=local_light_already_baked(light,wp_input);
        if (already_baked && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001))) { continue; }
        if (!direct_light_source_enabled(light)) {
            continue;
        }
        let delta = light.position_radius.xyz - wp_input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light >= radius || distance_to_light <= 0.0001) {
            continue;
        }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        let emission_visibility = emitter_visibility(light, light_direction);
        let shadow_visibility = local_light_shadow_rgb(light, wp_input.world_position, normal);
        var energy = float3(0.0);
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if (!q3map_fast_contribution_visible(light_scalar)) {
                continue;
            }
            energy = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            result.diffuse_factor += energy;
        } else {
            let attenuation = local_light_attenuation(light, distance_to_light);
            energy = light.color_intensity.rgb
                * light.color_intensity.a
                * attenuation
                * emission_visibility
                * shadow_visibility;
            result.diffuse_factor += select(already_baked, vec3(0.0), energy * ndotl * local_light_surface_scale(light));
        }
        if (ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001) && ndotl > 0.0) {
            result.wet_specular += energy
                * weather_light_specular(specular_normal, view_direction, light_direction, weather);
        }
    }
    return result;
}



float3 clustered_dynamic_light_pbr(VertexOut wp_input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
    if (!(ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return float3(0.0);
    }
    if (baked_local_receiver(wp_input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !dynamic_light_debug_enabled()) {
        return float3(0.0);
    }
    let cluster = cluster_for_fragment(wp_input);
    let surface = pbr_surface_for_path(wp_input, albedo, uv, weather, shared_frame, shared_surface);
    let n = surface.n;
    let v = surface.v;
    var illumination = float3(0.0);
    for (var i = 0u; i < min(cluster.count, 32u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        if (local_light_already_baked(light,wp_input)) { continue; }
        if (!direct_light_source_enabled(light)) {
            continue;
        }
        let delta = light.position_radius.xyz - wp_input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light >= radius || distance_to_light <= 0.0001) {
            continue;
        }
        let l = delta / distance_to_light;
        let h = normalize(v + l);
        let ndotl = max(dot(n, l), 0.0);
        let emission_visibility = emitter_visibility(light, l);
        let shadow_visibility = local_light_shadow_rgb(light, wp_input.world_position, n);
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if (!q3map_fast_contribution_visible(light_scalar)) {
                continue;
            }
            
            
            let radiance = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            illumination += albedo * radiance;
            continue;
        }
        if (ndotl <= 0.0) {
            continue;
        }
        let attenuation = local_light_attenuation(light, distance_to_light);
        let radiance = light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emission_visibility
            * shadow_visibility
            * local_light_surface_scale(light);
        illumination += evaluate_clustered_pbr_value(surface, h, l, albedo,
            radiance, ndotl, local_light_already_baked(light,wp_input));
    }
    return illumination;
}


float3 evaluate_clustered_pbr_value(PbrSurface surface, float3 h, float3 l, float3 albedo, float3 radiance, float ndotl, bool already_baked) {
    let specular_n = surface.specular_n;
    let v = surface.v;
    let ndf = distribution_ggx(specular_n, h, surface.roughness);
    let g = geometry_smith(specular_n, v, l, surface.roughness);
    let f = fresnel_schlick(max(dot(h, v), 0.0), surface.f0);
    let spec_ndotl = max(dot(specular_n, l), 0.0);
    let denominator = max(4.0 * max(dot(specular_n, v), 0.0) * max(spec_ndotl, 1e-4), 1e-4);
    let specular = (ndf * g / denominator) * f;
    let kd = (float3(1.0) - f) * (1.0 - surface.metallic);
    let diffuse = kd * albedo / 3.14159265359;
    return select(already_baked, vec3(0.0), diffuse * radiance * ndotl) + specular * radiance * spec_ndotl;
}



