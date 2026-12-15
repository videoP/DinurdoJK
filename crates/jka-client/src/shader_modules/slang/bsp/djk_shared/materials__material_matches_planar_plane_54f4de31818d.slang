

bool material_matches_planar_plane(float4 selected_plane) {
let material_len2 = dot(material.planar_plane.xyz, material.planar_plane.xyz);
    if ((material_len2 <= 0.5)) {
        return false;
    }
    let material_n = normalize(material.planar_plane.xyz);
    let selected_n = normalize(selected_plane.xyz);
    let alignment = dot(material_n, selected_n);
    let plane_delta = djk_select(
        abs(material.planar_plane.w + selected_plane.w),
        abs(material.planar_plane.w - selected_plane.w),
        alignment >= 0.0
    );
    return abs(alignment) > 0.999 && plane_delta < 2.0;
}


int planar_slot_for_surface(VertexOut input, bool promoted_environment) {
if ((!ENABLE_PLANAR_REFLECTIONS || planar_reflection.viewport.z <= 0.5)) {
        return -1;
    }
    let active_count = min(uint(planar_reflection.viewport.z + 0.5), 4u);
    for (var slot = 0u; slot < 4u; slot = slot + 1u) {
        if ((slot >= active_count)) {
            break;
        }
        let selected_plane = planar_reflection.planes[slot];
        let selected_n_len2 = dot(selected_plane.xyz, selected_plane.xyz);
        if ((selected_n_len2 <= 0.5)) {
            continue;
        }
        if ((promoted_environment)) {
            
            
            
            let selected_n = normalize(selected_plane.xyz);
            let distance_to_plane = abs(dot(selected_n, input.world_position) + selected_plane.w);
            if ((distance_to_plane < 0.5)) {
                return int(slot);
            }
        } else if ((material_matches_planar_plane(selected_plane))) {
            return int(slot);
        }
    }
    return -1;
}


float4 load_planar_texel(int2 pixel, int2 maximum, int slot) {
return textureLoad(
        planar_reflection_texture,
        clamp(pixel, int2(0), maximum),
        slot,
        0
    );
}


float4 sample_planar_reflection(float2 fragment_position, int slot, bool soften_environment) {
let dimensions_u = textureDimensions(planar_reflection_texture);
    let dimensions = float2(float(dimensions_u.x), float(dimensions_u.y));
    let main_viewport = max(planar_reflection.viewport.xy, float2(1.0));
    let pixel = int2(floor(fragment_position * dimensions / main_viewport));
    let maximum = int2(
        max(int(dimensions_u.x) - 1, 0),
        max(int(dimensions_u.y) - 1, 0)
    );
    let center = load_planar_texel(pixel, maximum, slot);
    if ((!soften_environment)) {
        return center;
    }

    
    
    
    
    
    
    let uv = clamp(
        fragment_position / main_viewport,
        float2(0.0),
        float2(1.0)
    );
    let texel = 1.0 / max(dimensions, float2(1.0));
    let radius = texel * 3.0;
    let softened =
        textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv, slot, 0.0) * 0.36
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv + float2(radius.x, 0.0), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv - float2(radius.x, 0.0), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv + float2(0.0, radius.y), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv - float2(0.0, radius.y), slot, 0.0) * 0.16;
    return float4(softened.rgb * 0.90, softened.a);
}


float baked_luminance(float3 rgb) {
return dot(rgb, float3(0.2126, 0.7152, 0.0722));
}


float old_sun_texel_visible(int2 pixel, float receiver_depth, float sky_receiver_depth, float depth_bias) {
let sky = textureLoad(sky_admission_texture, pixel, 4, 0);
    let caster = textureLoad(shadow_texture, pixel, 4, 0);
    let sky_ok = sky > 0.000001 && sky >= sky_receiver_depth - 0.0005;
    let caster_ok = receiver_depth + depth_bias >= caster;
    return djk_select(0.0, 1.0, sky_ok && caster_ok);
}


float original_sun_visibility(VertexOut input, float3 normal) {
let toward_old = normalize(lighting_settings.baked_sun_direction_strength.xyz);
    
    
    let receiver = input.world_position + toward_old * 1.5;
    let clip = mul(float4(receiver, 1.0), lighting_settings.original_sun_shadow_view_proj);
    if ((clip.w <= 0.0)) { return 0.0; }
    let ndc = clip.xyz / clip.w;
    if ((any(abs(ndc.xy) >= float2(0.995)) || ndc.z <= 0.0 || ndc.z >= 1.0)) { return 0.0; }
    let dims = int2(textureDimensions(shadow_texture));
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
        let corner = float2(djk_select(-1.0, 1.0, (k & 1) != 0),
            djk_select(-1.0, 1.0, (k & 2) != 0));
        let loc = clamp(int2(floor(texel_center + corner * radius)),
            int2(0), dims - int2(1));
        sum += old_sun_texel_visible(loc, ndc.z, encoded_receiver_depth, depth_bias);
    }
    if ((sum <= 0.0 || sum >= 5.0 || radius <= 0.001)) {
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
// Absolute sky irradiance for Realtime only; never sample authored RGB.
float3 realtime_bsp_sky(float2 uv) {
    if ((lighting_settings.baked_sun_debug_mode.w & (1u << 6u)) == 0u) { return float3(0.0); }
    if (uv.x < 0.0 || uv.y < 0.0) { return float3(0.0); }
    if ((material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) != 0u) { return float3(0.0); }
    let packed = textureSampleLevel(static_sun_aux, lightmap_sampler, uv, 0.0);
    if (abs(packed.r - 0.5) > 0.01) { return float3(0.0); }
    return packed.gba / max(float3(1.0) - packed.gba, float3(0.001));
}

float3 relit_environment_overlay_gain(float2 uv, float3 position, float3 normal) {
    if ((lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) == 0u) {
        return max(textureSampleLevel(lightmap_texture, lightmap_sampler, uv, 0.0).rgb, float3(0.0));
    }
    float3 gain = max(lighting_settings.map_ambient.rgb, float3(0.0)) + realtime_bsp_sky(uv);
    if ((!ENABLE_RUNTIME_CELESTIAL || lighting_settings.runtime_sun_radiance.w < 0.5)) { return gain; }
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
let packed = textureSampleLevel(static_sun_aux, lightmap_sampler, uv, 0.0).gba;
    return packed / max(float3(1.0) - packed, float3(0.001));
}


float3 baked_indirect_tone(float3 rgb) {
let intensity = lighting_settings.baked_indirect_adjust.x;
    let saturation = lighting_settings.baked_indirect_adjust.y;
    let luminance = max(baked_luminance(rgb), 0.0);
    var curve_gain = 1.0;
    let power = lighting_settings.baked_indirect_curve.x;
    if ((power > 1.0001)) {
        
        
        
        let low_light_gain = pow(clamp(luminance, 0.0, 1.0), power - 1.0);
        let highlight_weight = smoothstep(0.35, 0.85, luminance) *
            lighting_settings.baked_indirect_curve.y;
        curve_gain = lerp(low_light_gain, 1.0, highlight_weight);
    }
    let gray = float3(luminance);
    return max(lerp(gray, rgb, saturation) * (intensity * curve_gain), float3(0.0));
}


float3 baked_file_to_linear(float3 rgb) {
return djk_select(rgb / 12.92, pow((rgb + float3(0.055)) / 1.055, float3(2.4)), rgb > float3(0.04045));
}


float3 baked_linear_to_file(float3 rgb) {
return djk_select(rgb * 12.92, 1.055 * pow(max(rgb, float3(0.0)), float3(1.0 / 2.4)) - 0.055, rgb > float3(0.0031308));
}


float3 subtract_authored_baked_sun(float3 lightmap, float flux, VertexOut input) {
let fit = input.baked_sun_fit;
    let strength = lighting_settings.baked_sun_direction_strength.w;
    var remaining = lightmap;
    if ((strength > 0.0 && flux > 0.0)) {
        var encoded = lightmap;
        if ((fit.w > 0.0)) { encoded = baked_linear_to_file(encoded); }
        let compensated = encoded * abs(fit.w);
        let maximum = max(max(compensated.r, compensated.g), compensated.b);
        
        
        var raw_gamma = compensated * 255.0;
        if ((fit.x > 0.0)) {
            let raw_maximum = -fit.x * log(max(1.0 - min(maximum, 254.5 / 255.0), 0.5 / 255.0));
            raw_gamma = compensated / max(maximum, 0.00001) * raw_maximum;
        }
        let raw = pow(max(raw_gamma / 255.0, float3(0.0)), float3(fit.y)) * 255.0;
        let direct = lighting_settings.baked_sun_radiance.rgb * (255.0 * flux * strength);
        let residual = max(raw - direct, float3(0.0));
        let gamma_residual = pow(residual / 255.0, float3(1.0 / fit.y)) * 255.0;
        let peak = max(max(gamma_residual.r, gamma_residual.g), gamma_residual.b);
        encoded = gamma_residual / max(peak, 255.0) / abs(fit.w);
        if ((fit.x > 0.0)) {
            encoded = gamma_residual / max(peak, 0.00001) * (1.0 - exp(-peak / fit.x)) / abs(fit.w);
        }
        if ((fit.w > 0.0)) { encoded = baked_file_to_linear(encoded); }
        remaining = min(lightmap, max(encoded, float3(0.0)));
    }
    let debug_mode = lighting_settings.baked_sun_debug_mode.x;
    if ((debug_mode == 1u)) {
        let fraction = clamp((baked_luminance(lightmap) - baked_luminance(remaining)) / max(baked_luminance(lightmap), 0.001), 0.0, 1.0);
        return float3(fraction, fraction * 0.16, 0.0);
    }
    if ((debug_mode == 2u)) {
        let facing = max(dot(normalize(input.world_normal), normalize(lighting_settings.baked_sun_direction_strength.xyz)), 0.001);
        let visibility = clamp(flux / facing, 0.0, 1.0);
        return lerp(float3(1.0, 0.03, 0.02), float3(0.02, 1.0, 0.03), visibility);
    }
    return remaining;
}


float3 sample_authored_baked_sun(float3 lightmap, VertexOut input) {
if ((lighting_settings.baked_sun_direction_strength.w <= 0.0 && lighting_settings.baked_sun_debug_mode.x == 0u)) {
        return baked_indirect_tone(lightmap);
    }
    let dimensions = int2(textureDimensions(lightmap_texture));
    let position = input.lightmap_uv * float2(dimensions) - float2(0.5);
    let origin = int2(floor(position));
    let fraction = frac(position);
    int2 offsets[4] = {int2(0, 0), int2(1, 0), int2(0, 1), int2(1, 1)};
    let weights = float4((1.0 - fraction.x) * (1.0 - fraction.y), fraction.x * (1.0 - fraction.y),
        (1.0 - fraction.x) * fraction.y, fraction.x * fraction.y);
    var result = float3(0.0);
    for (var i = 0u; i < 4u; i += 1u) {
        let coordinate = clamp(origin + offsets[i], int2(0), dimensions - int2(1));
        let texel = textureLoad(lightmap_texture, coordinate, 0);
        result += subtract_authored_baked_sun(texel.rgb, texel.a, input) * weights[i];
    }
    if ((lighting_settings.baked_sun_debug_mode.x == 0u)) { return baked_indirect_tone(result); }
    return result;
}
