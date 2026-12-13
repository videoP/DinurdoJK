

float openjk_dlight_fallback_texel(int2 coord) {
let x = float(clamp(coord.x, 0, 15));
    let y = float(clamp(coord.y, 0, 15));
    let dx = 7.5 - x;
    let dy = 7.5 - y;
    let distance_sq = max(dx * dx + dy * dy, 1.0e-6);
    var value = 4000.0 / distance_sq;
    if ((value > 255.0)) {
        value = 255.0;
    } else if ((value < 75.0)) {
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


float3 openjk_projected_dlight_contribution(VertexOut input) {
if ((!ENABLE_LEGACY_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return float3(0.0);
    }

    let transient_start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let transient_count = min(lighting_settings.values.y - transient_start, 32u);
    let dlight_bits = input.legacy_dlight_bits;
    if ((transient_count == 0u || dlight_bits == 0u)) {
        return float3(0.0);
    }

    
    
    
    
    let dp_x = ddx(input.world_position);
    let dp_y = ddy(input.world_position);
    let plane_cross = cross(dp_x, dp_y);
    let plane_len_sq = dot(plane_cross, plane_cross);
    if ((plane_len_sq < 1.0e-10)) {
        return float3(0.0);
    }
    var plane_normal = plane_cross * rsqrt(plane_len_sq);
    if ((dot(plane_normal, input.world_normal) < 0.0)) {
        plane_normal = -plane_normal;
    }

    
    
    
    
    let diffuse = base_texel_linear(textureSample(base_texture, base_sampler, input.uv)).rgb;
    var contribution = float3(0.0);

    for (var bit = 0u; bit < transient_count; bit += 1u) {
        if (((dlight_bits & (1u << bit)) == 0u)) {
            continue;
        }
        let light = dynamic_lights[transient_start + bit];
        if ((light.shadow.w < 0.5)) {
            continue;
        }

        let radius = max(light.position_radius.w, 1.0);
        let radius_sq = radius * radius;
        let to_light = light.position_radius.xyz - input.world_position;
        if ((light.shadow.y < 0.0)) {
            let distance = length(to_light);
            if ((distance > 1.0e-5)) {
                let ndotl = max(dot(normalize(input.world_normal), to_light / distance), 0.0);
                contribution += diffuse * light.color_intensity.rgb * light.color_intensity.a
                    * local_light_attenuation(light, distance) * ndotl * local_light_surface_scale(light);
            }
            continue;
        }
        let plane_distance = dot(plane_normal, to_light);
        
        if ((plane_distance <= 0.0 || plane_distance >= radius)) {
            continue;
        }

        let projected_radius_sq = radius_sq - plane_distance * plane_distance;
        if ((projected_radius_sq <= 1.0e-6)) {
            continue;
        }
        let planar = to_light - plane_normal * plane_distance;
        let planar_distance = length(planar);
        let projected_radius = sqrt(projected_radius_sq);
        if ((planar_distance >= projected_radius)) {
            continue;
        }

        
        
        
        let projected_texel_radius = 0.5 * planar_distance / projected_radius;
        let dlight_image = sample_openjk_dlight_fallback(
            float2(0.5 + projected_texel_radius, 0.5)
        );
        if ((dlight_image <= 0.0)) {
            continue;
        }

        let plane_modulate = 1.0 - (plane_distance * plane_distance) / radius_sq;
        let distance_to_light = length(to_light);
        if ((distance_to_light <= 1.0e-5)) { continue; }
        let emission_visibility = emitter_visibility(light, to_light / distance_to_light);
        if ((emission_visibility <= 0.0)) { continue; }
        
        
        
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
