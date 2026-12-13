




LegacyDynamicLighting legacy_dynamic_light(VertexOut input) {
LegacyDynamicLighting result = (LegacyDynamicLighting)0;
    result.diffuse_factor = float3(0.0);
    result.wet_specular = float3(0.0);
    if ((!ENABLE_LEGACY_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return result;
    }

    let transient_start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let transient_count = min(lighting_settings.values.y - transient_start, 32u);
    if ((transient_count == 0u)) { return result; }

    
    
    
    
    
    
    
    let dlight_bits = input.legacy_dlight_bits;
    if ((dlight_bits == 0u)) { return result; }

    
    
    
    let dp_x = ddx(input.world_position);
    let dp_y = ddy(input.world_position);
    let plane_cross = cross(dp_x, dp_y);
    let plane_len_sq = dot(plane_cross, plane_cross);
    if ((plane_len_sq < 1.0e-10)) { return result; }
    var plane_normal = plane_cross * rsqrt(plane_len_sq);
    if ((dot(plane_normal, input.world_normal) < 0.0)) {
        plane_normal = -plane_normal;
    }

    for (var bit = 0u; bit < transient_count; bit += 1u) {
        if (((dlight_bits & (1u << bit)) == 0u)) { continue; }
        let light = dynamic_lights[transient_start + bit];
        if ((light.shadow.w < 0.5)) { continue; }

        let radius = max(light.position_radius.w, 1.0);
        let radius_sq = radius * radius;
        let delta = light.position_radius.xyz - input.world_position;
        if ((light.shadow.y < 0.0)) {
            let distance = length(delta);
            if ((distance > 1.0e-5)) {
                let ndotl = max(dot(normalize(input.world_normal), delta / distance), 0.0);
                result.diffuse_factor += light.color_intensity.rgb * light.color_intensity.a
                    * local_light_attenuation(light, distance) * ndotl * local_light_surface_scale(light);
            }
            continue;
        }
        let plane_distance = dot(plane_normal, delta);
        if ((plane_distance <= 0.0 || plane_distance >= radius)) { continue; }

        let projected_radius_sq = max(radius_sq - plane_distance * plane_distance, 1.0e-4);
        let planar_distance_sq = max(dot(delta, delta) - plane_distance * plane_distance, 0.0);
        let radial_sq = planar_distance_sq / projected_radius_sq;
        if ((radial_sq >= 1.0)) { continue; }
        let x = 1.0 - radial_sq;
        let blob = x * x * (3.0 - 2.0 * x);
        let plane_modulate = max(1.0 - (plane_distance * plane_distance) / radius_sq, 0.0);
        let distance_to_light = length(delta);
        if ((distance_to_light <= 1.0e-5)) { continue; }
        let emission_visibility = emitter_visibility(light, delta / distance_to_light);
        if ((emission_visibility <= 0.0)) { continue; }
        result.diffuse_factor += light.color_intensity.rgb
            * light.color_intensity.a
            * plane_modulate
            * blob
            * emission_visibility
            * 0.225;
    }
    return result;
}
