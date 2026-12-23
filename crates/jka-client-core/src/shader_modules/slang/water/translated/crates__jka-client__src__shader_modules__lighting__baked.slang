// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/lighting/baked.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct StaticLightGridSettings {
    float4 origin_enabled;
    float4 inv_size;
    float4 bounds;
};



struct StaticPbrLighting {
    float3 diffuse_factor;
    float3 specular;
    float3 ibl_radiance;
};



struct VertexLightgridSample {
    float4 direction;
    float4 lighting;
};



float3 pbr_lightgrid_uvw(float3 position, float3 origin, float3 inverse_size, float3 bounds) {
    let grid = clamp((position - origin) * inverse_size, float3(0.0), max(bounds - float3(1.0), float3(0.0)));
    return (grid + float3(0.5)) / max(bounds, float3(1.0));
}




float3 pbr_lightgrid_direction(float3 encoded, float3 geometric_normal) {
    let direction = encoded * 2.0 - float3(1.0);
    if (dot(direction, direction) > 1e-5) {
        let normalized = normalize(direction);
        if (dot(normalized, geometric_normal) > 0.2) { return normalized; }
    }
    return geometric_normal;
}

VertexLightgridSample sample_vertex_static_lightgrid(float3 world_position, float3 geometric_normal) {
    var result: VertexLightgridSample = (VertexLightgridSample)0;
    result.direction = float4(0.0);
    result.lighting = float4(0.0);
    let has_pbr_brdf_map = (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    if (!PBR_VERTEX_LIGHTGRID
        || !ENABLE_PBR
        || !ENABLE_DELUXE
        || static_lightgrid.origin_enabled.w < 0.5
        || (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_VERTEX_LIT)) == 0u
        || !has_pbr_brdf_map) {
        return result;
    }
    let jka_position = float3(world_position.x, -world_position.z, world_position.y);
    let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
        static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
    let sampled = wp_sample_level(static_lightgrid_direction, static_lightgrid_sampler, uvw, 0.0);
    if (sampled.a > 0.0) {
        
        
        
        let direction = pbr_lightgrid_direction(sampled.rgb, geometric_normal);
        result.direction = float4(direction, 1.0);
    }
    return result;
}

float q3map_effective_distance(PointLight light, float distance_to_light) {
    let extra_distance = max(light.shadow.z, 0.0);
    return max(16.0, sqrt(distance_to_light * distance_to_light + extra_distance * extra_distance));
}

float q3map_surface_angle(PointLight light, float ndotl) {
    if (light.shadow.y <= 0.5) {
        return ndotl;
    }
    
    
    if (light.emitter.w > -1.5) {
        return 1.0;
    }
    var angle = ndotl;
    if (light.emitter.w < -2.0001) {
        let angle_scale = max(-light.emitter.w - 2.0, 1.0e-5);
        angle = min(angle / angle_scale, 1.0);
    }
    return max(angle, 0.0);
}



float q3map_light_scalar(PointLight light, float distance_to_light, float surface_angle) {
    
    
    let intensity = light.color_intensity.a;
    let distance = q3map_effective_distance(light, distance_to_light);
    if (light.shadow.y > 1.5) {
        
        
        return max(intensity * surface_angle / (distance * distance), 0.0);
    }
    if (light.shadow.y > 0.5) {
        
        
        
        
        let radius = max(light.position_radius.w, 1.0);
        return intensity * (1.0 / 8000.0) * max(surface_angle - distance / radius, 0.0);
    }
    return 0.0;
}

bool q3map_fast_contribution_visible(float light_scalar) {
    
    
    
    return light_scalar > (1.0 / 255.0);
}



float4 baked_additive_vertex_gain(float4 color, float packed_rgb) {
    let packed = uint(round(packed_rgb));
    let authored = float3(float((packed >> 16u) & 255u),
        float((packed >> 8u) & 255u), float(packed & 255u)) / 255.0;
    
    
    
    
    let gain = color.rgb / max(authored, float3(1.0 / 255.0));
    return float4(clamp(gain, float3(0.0), float3(1.0)), color.a);
}



bool baked_local_moving_maybe(PointLight light, float3 position) {
    if (!ENABLE_LOCAL_SHADOWS || (lighting_settings.baked_sun_debug_mode.w & 1u) == 0u || light.shadow.x < 0.5) { return false; }
    if (light.shape.x < 0.0) {
        let d=position-light.position_radius.xyz; let a=abs(d);
        var face=select(d.x>=0.0, 0u, 1u);
        if (a.y>a.x && a.y>=a.z) { face=select(d.y>=0.0, 2u, 3u); }
        if (a.z>a.x && a.z>a.y) { face=select(d.z>=0.0, 4u, 5u); }
        let packed = uint(-light.shape.x - 1.0);
        if ((packed & (1u << face)) == 0u) { return false; }
        
        
        
        let octants = (packed >> 6u) & 255u;
        if (octants != 0u) {
            let octant = select(d.x >= 0.0, 1u, 0u)
                | select(d.y >= 0.0, 2u, 0u)
                | select(d.z >= 0.0, 4u, 0u);
            if ((octants & (1u << octant)) == 0u) { return false; }
        }
    }
    return true;
}
float baked_local_moving_visibility(PointLight light, float3 position, float3 normal) {
    if (!baked_local_moving_maybe(light,position)) { return 1.0; }
    var moving=light;
    let cubes=wp_layers(local_shadow_texture);
    if (cubes < 16u) { return 1.0; }
    moving.shadow.x += 8.0;
    return sample_local_shadow_visibility(moving,position,normal);
}



float3 rend2_baked_color(float3 albedo, float3 illumination, float3 diffuse_factor, float3 specular, bool legacy) {
    if (legacy) {
        return legacy_rgb_decode(legacy_rgb_encode(albedo) * legacy_rgb_encode(illumination) * diffuse_factor + specular);
    }
    return albedo * illumination * diffuse_factor + specular;
}

float3 rend2_baked_light_factors(float geometric_ndotl, float mapped_ndotl) {
    let direct_scale = 1.0 / max(geometric_ndotl, 0.25);
    let ambient_share = max(1.0 - geometric_ndotl * direct_scale, 0.0);
    return float3(direct_scale, ambient_share, mapped_ndotl * direct_scale + ambient_share);
}




float rend2_baked_specular_lobe(float roughness, float nh, float nv, float nl) {
    let a2 = roughness * roughness;
    let d = (nh * a2 - nh) * nh + 1.0;
    let visibility = 0.5 / max(
        nl * (nv * (1.0 - roughness) + roughness)
        + nv * (nl * (1.0 - roughness) + roughness), 1e-6);
    return a2 * visibility * nl / max(d * d, 1e-8);
}

StaticPbrLighting static_baked_pbr(VertexOut wp_input, float3 albedo, float2 uv, float3 lightmap_color, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
    var result: StaticPbrLighting = (StaticPbrLighting)0;
    result.diffuse_factor = float3(1.0);
    result.specular = float3(0.0);
    result.ibl_radiance = lightmap_color;
    if (!ENABLE_PBR || !ENABLE_DELUXE) {
        return result;
    }

    
    
    let geometric_n = normalize(wp_input.world_normal);
    var l = geometric_n;
    let deluxe_sample = wp_sample(deluxemap_texture, lightmap_sampler, wp_input.lightmap_uv);
    let jka_direction = deluxe_sample.rgb * 2.0 - float3(1.0);
    let renderer_direction = float3(jka_direction.x, jka_direction.z, -jka_direction.y);
    let compiled_deluxe = pbr_settings.deluxe.x > 0.5 && deluxe_sample.a > 0.5 && dot(renderer_direction, renderer_direction) >= 1e-5;
    if (compiled_deluxe) {
        l = normalize(renderer_direction);
    } else if (static_lightgrid.origin_enabled.w > 0.5) {
        if (PBR_VERTEX_LIGHTGRID) {
            
            
            let interpolated_direction = wp_input.pbr_lightgrid_direction.rgb;
            if (wp_input.pbr_lightgrid_direction.a > 0.0
                && dot(interpolated_direction, interpolated_direction) > 1e-5) {
                l = normalize(interpolated_direction);
            }
        } else {
            
            let jka_position = float3(wp_input.world_position.x, -wp_input.world_position.z, wp_input.world_position.y);
            let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
                static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
            let encoded_direction = wp_sample(static_lightgrid_direction, static_lightgrid_sampler, uvw);
            if (encoded_direction.a > 0.0) {
                l = pbr_lightgrid_direction(encoded_direction.rgb, geometric_n);
            }
        }
    }

    let surface = pbr_surface_for_path(wp_input, albedo, uv, weather, shared_frame, shared_surface);
    return evaluate_baked_pbr_value(result, surface, l, lightmap_color,
        clamp(pbr_settings.deluxe.y, 0.0, 1.0), ENABLE_DELUXE_SPECULAR,
        pbr_settings.values.w != 0u);
}


StaticPbrLighting evaluate_baked_pbr_value(StaticPbrLighting initial, PbrSurface surface, float3 l, float3 lightmap_color, float deluxe_specular_scale, bool enable_specular, bool legacy) {
    var result = initial;
    let factors = rend2_baked_light_factors(max(dot(surface.geometric_n, l), 0.0), max(dot(surface.n, l), 0.0));
    result.diffuse_factor = float3(factors.z * (1.0 - surface.metallic) * lerp(1.0, surface.ao, factors.y));
    result.ibl_radiance = lightmap_color * (factors.x * 3.14159265359 + factors.y * surface.ao);

    if (enable_specular && deluxe_specular_scale > 0.0) {
        let n = surface.specular_n;
        let v = surface.v;
        let ndotl = max(dot(n, l), 0.0);
        let ndotv = abs(dot(n, v)) + 1e-5;
        let half_vector = v + l;
        if (ndotl > 0.0 && dot(half_vector, half_vector) > 1e-8) {
            let h = normalize(half_vector);
            let lobe = rend2_baked_specular_lobe(surface.roughness, max(dot(n, h), 0.0), ndotv, ndotl);
            let f = fresnel_schlick(max(dot(h, v), 0.0), select(legacy, surface.baked_f0, surface.f0));
            let radiance = select(legacy, legacy_rgb_encode(lightmap_color), lightmap_color);
            result.specular = f * radiance * factors.x * lobe * deluxe_specular_scale;
        }
    }
    return result;
}



float baked_luminance(float3 rgb) {
    return dot(rgb, float3(0.2126, 0.7152, 0.0722));
}

float old_sun_texel_visible(int2 pixel, float receiver_depth, float sky_receiver_depth, float depth_bias) {
    let sky = wp_load(sky_admission_texture, pixel, 4, 0);
    let caster = wp_load(shadow_texture, pixel, 4, 0);
    let sky_ok = sky > 0.000001 && sky >= sky_receiver_depth - 0.0005;
    let caster_ok = receiver_depth + depth_bias >= caster;
    return select(sky_ok && caster_ok, 1.0, 0.0);
}

float original_sun_visibility(VertexOut wp_input, float3 normal) {
    let toward_old = normalize(lighting_settings.baked_sun_direction_strength.xyz);
    
    
    let receiver = wp_input.world_position + toward_old * 1.5;
    let clip = mul(float4(receiver, 1.0), lighting_settings.original_sun_shadow_view_proj);
    if (clip.w <= 0.0) { return 0.0; }
    let ndc = clip.xyz / clip.w;
    if (any(abs(ndc.xy) >= float2(0.995)) || ndc.z <= 0.0 || ndc.z >= 1.0) { return 0.0; }
    let dims = int2(wp_dims(shadow_texture));
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5);
    let texel_center = uv * float2(dims);
    let old_layer = 4;
    let encoded_receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let slope = 1.0 - max(dot(normalize(normal), toward_old), 0.0);
    let depth_bias = 0.00035 + 0.001 * slope;
    
    
    let radius = lighting_settings.baked_indirect_adjust.z;
    let center_pixel = clamp(int2(floor(texel_center)), int2(0), dims - int2(1));
    var sum = old_sun_texel_visible(center_pixel, ndc.z, encoded_receiver_depth, depth_bias);
    for (var k = 0; k < 4; k += 1) {
        let corner = float2(select((k & 1) != 0, 1.0, -1.0),
            select((k & 2) != 0, 1.0, -1.0));
        let loc = clamp(int2(floor(texel_center + corner * radius)),
            int2(0), dims - int2(1));
        sum += old_sun_texel_visible(loc, ndc.z, encoded_receiver_depth, depth_bias);
    }
    if (sum <= 0.0 || sum >= 5.0 || radius <= 0.001) {
        return sum * 0.2;
    }
    
    var visible = 0.0;
    for (var y = 0; y < 4; y += 1) {
        for (var x = 0; x < 4; x += 1) {
            let step_xy = (float2(float(x), float(y)) - float2(1.5)) / 1.5;
            let loc = clamp(int2(floor(texel_center + step_xy * radius)),
                int2(0), dims - int2(1));
            visible += old_sun_texel_visible(loc, ndc.z, encoded_receiver_depth, depth_bias);
        }
    }
    return visible * 0.0625;
}



// Match the WGSL environmental overlay receiver; no new material variant.
float3 relit_environment_overlay_gain(float2 uv, float3 position, float3 normal) {
    if ((lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) == 0u) {
        return max(wp_sample_level(lightmap_texture, lightmap_sampler, uv, 0.0).rgb, float3(0.0));
    }
    float3 gain = max(lighting_settings.map_ambient.rgb, float3(0.0));
    if (lighting_settings.runtime_sun_radiance.w < 0.5) { return gain; }
    float facing = max(dot(normalize(normal), normalize(lighting_settings.runtime_sun_direction.xyz)), 0.0);
    if (facing <= 0.0) { return gain; }
    if (all(lighting_settings.runtime_sun_radiance.rgb <= float3(0.0))) { return gain; }
    VertexOut receiver = (VertexOut)0;
    receiver.world_position = position;
    receiver.world_normal = normal;
    receiver.lightmap_uv = uv;
    return gain + lighting_settings.runtime_sun_radiance.rgb * facing * sun_shadow_transmission(receiver, normal);
}

float3 baked_sky_overlay_gain(float2 uv) {
    let packed = wp_sample_level(static_sun_aux, lightmap_sampler, uv, 0.0).gba;
    return packed / max(float3(1.0) - packed, float3(0.001));
}

float3 baked_indirect_tone(float3 rgb) {
    let intensity = lighting_settings.baked_indirect_adjust.x;
    let saturation = lighting_settings.baked_indirect_adjust.y;
    let luminance = max(baked_luminance(rgb), 0.0);
    var curve_gain = 1.0;
    let power = lighting_settings.baked_indirect_curve.x;
    if (power > 1.0001) {
        
        
        
        let low_light_gain = pow(clamp(luminance, 0.0, 1.0), power - 1.0);
        let highlight_weight = smoothstep(0.35, 0.85, luminance) *
            lighting_settings.baked_indirect_curve.y;
        curve_gain = lerp(low_light_gain, 1.0, highlight_weight);
    }
    let gray = float3(luminance);
    return max(lerp(gray, rgb, saturation) * (intensity * curve_gain), float3(0.0));
}



float3 baked_file_to_linear(float3 rgb) {
    return select(rgb > float3(0.04045), pow((rgb + float3(0.055)) / 1.055, float3(2.4)), rgb / 12.92);
}
float3 baked_linear_to_file(float3 rgb) {
    return select(rgb > float3(0.0031308), 1.055 * pow(max(rgb, float3(0.0)), float3(1.0 / 2.4)) - 0.055, rgb * 12.92);
}
float3 subtract_authored_baked_sun(float3 lightmap, float flux, VertexOut wp_input) {
    let fit = wp_input.baked_sun_fit;
    let strength = lighting_settings.baked_sun_direction_strength.w;
    var remaining = lightmap;
    if (strength > 0.0 && flux > 0.0) {
        var encoded = lightmap;
        if (fit.w > 0.0) { encoded = baked_linear_to_file(encoded); }
        let compensated = encoded * abs(fit.w);
        let maximum = max(max(compensated.r, compensated.g), compensated.b);
        
        
        var raw_gamma = compensated * 255.0;
        if (fit.x > 0.0) {
            let raw_maximum = -fit.x * log(max(1.0 - min(maximum, 254.5 / 255.0), 0.5 / 255.0));
            raw_gamma = compensated / max(maximum, 0.00001) * raw_maximum;
        }
        let raw = pow(max(raw_gamma / 255.0, float3(0.0)), float3(fit.y)) * 255.0;
        let direct = lighting_settings.baked_sun_radiance.rgb * (255.0 * flux * strength);
        let residual = max(raw - direct, float3(0.0));
        let gamma_residual = pow(residual / 255.0, float3(1.0 / fit.y)) * 255.0;
        let peak = max(max(gamma_residual.r, gamma_residual.g), gamma_residual.b);
        encoded = gamma_residual / max(peak, 255.0) / abs(fit.w);
        if (fit.x > 0.0) {
            encoded = gamma_residual / max(peak, 0.00001) * (1.0 - exp(-peak / fit.x)) / abs(fit.w);
        }
        if (fit.w > 0.0) { encoded = baked_file_to_linear(encoded); }
        remaining = min(lightmap, max(encoded, float3(0.0)));
    }
    let debug_mode = lighting_settings.baked_sun_debug_mode.x;
    if (debug_mode == 1u) {
        let fraction = clamp((baked_luminance(lightmap) - baked_luminance(remaining)) / max(baked_luminance(lightmap), 0.001), 0.0, 1.0);
        return float3(fraction, fraction * 0.16, 0.0);
    }
    if (debug_mode == 2u) {
        let facing = max(dot(normalize(wp_input.world_normal), normalize(lighting_settings.baked_sun_direction_strength.xyz)), 0.001);
        let visibility = clamp(flux / facing, 0.0, 1.0);
        return lerp(float3(1.0, 0.03, 0.02), float3(0.02, 1.0, 0.03), visibility);
    }
    return remaining;
}



float3 sample_authored_baked_sun(float3 lightmap, VertexOut wp_input) {
    if (lighting_settings.baked_sun_direction_strength.w <= 0.0 && lighting_settings.baked_sun_debug_mode.x == 0u) {
        return baked_indirect_tone(lightmap);
    }
    let dimensions = int2(wp_dims(lightmap_texture));
    let position = wp_input.lightmap_uv * float2(dimensions) - float2(0.5);
    let origin = int2(floor(position));
    let fraction = frac(position);
    let offsets = wp_array_60b773f4d0(int2(0, 0), int2(1, 0), int2(0, 1), int2(1, 1));
    let weights = float4((1.0 - fraction.x) * (1.0 - fraction.y), fraction.x * (1.0 - fraction.y),
        (1.0 - fraction.x) * fraction.y, fraction.x * fraction.y);
    var result = float3(0.0);
    for (var i = 0u; i < 4u; i += 1u) {
        let coordinate = clamp(origin + offsets[i], int2(0), dimensions - int2(1));
        let texel = wp_load(lightmap_texture, coordinate, 0);
        result += subtract_authored_baked_sun(texel.rgb, texel.a, wp_input) * weights[i];
    }
    if (lighting_settings.baked_sun_debug_mode.x == 0u) { return baked_indirect_tone(result); }
    return result;
}



float3 light_bsp_surface(float3 lightmap, float flux, VertexOut wp_input) {
    
    
    
    
    
    let fully_realtime = (lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) != 0u;
    let static_receiver = !fully_realtime && static_sun_lightmap_receiver(wp_input);
    let cached_vertex = (lighting_settings.baked_sun_debug_mode.w & (1u << 12u)) != 0u && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE) && (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) == 0u && (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && wp_input.shell_kind == 0u;
    var unshadowed: float3 = (float3)0;
    if (fully_realtime) {
        unshadowed = lighting_settings.map_ambient.rgb;
    } else if (cached_vertex) {
        unshadowed = lightmap;
    } else if (static_receiver) {
        unshadowed = shade_composed_sun(lightmap, flux, wp_input);
    } else {
        unshadowed = select(composed_lightmap_receiver(wp_input), lightmap, remove_baked_sun(lightmap, flux, wp_input));
    }
    if (static_receiver && (lighting_settings.baked_sun_debug_mode.w & (1u<<11u))!=0u) return unshadowed;
    var remaining = unshadowed;
    if (!fully_realtime && !cached_vertex) { remaining = shade_baked_local(unshadowed, wp_input); }
    if (static_receiver || (cached_vertex && (lighting_settings.baked_sun_debug_mode.w & (1u << 13u)) != 0u) || lighting_settings.baked_sun_debug_mode.x != 0u
        || lighting_settings.runtime_sun_radiance.w < 0.5) {
        return remaining;
    }
    let facing = max(dot(normalize(wp_input.world_normal), normalize(lighting_settings.runtime_sun_direction.xyz)), 0.0);
    if (facing <= 0.0 || all(lighting_settings.runtime_sun_radiance.rgb <= float3(0.0))) { return remaining; }
    float3 visibility = sun_shadow_transmission(wp_input, wp_input.world_normal);
    return remaining + lighting_settings.runtime_sun_radiance.rgb * facing * visibility;
}


func wp_array_60b773f4d0(a0: int2, a1: int2, a2: int2, a3: int2) -> int2[4] { var a: int2[4] = {a0, a1, a2, a3}; return a; }
