// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/materials/additive.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




float4 legacy_additive_source(float4 source, float waveform, bool has_wave) {
    if (!has_wave) {
        return source;
    }
    if (waveform <= 0.0) {
        return float4(float3(0.0), source.a);
    }
    
    
    
    let texel_linear = max(source.rgb / waveform, float3(0.0));
    let vertex_wave_byte = round(clamp(waveform, 0.0, 1.0) * 255.0) / 255.0;
    return float4(legacy_rgb_decode(legacy_rgb_encode(texel_linear) * vertex_wave_byte), source.a);
}



float additive_time(Material m) {
    let elapsed = camera.camera_pos_time.w - m.params.w;
    return select(m.vector_t.w > 0.0, min(elapsed, m.vector_t.w), elapsed);
}
float2 additive_transform_uv(float2 raw, Material m) {
    var uv = raw;
    let time = additive_time(m);
    for (var i = 0u; i < 4u; i = i + 1u) {
        if (i >= m.header.y) { break; }
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if (kind == 1u) {
            let scroll = a.yz * time;
            uv += scroll - floor(scroll);
        } else if (kind == 2u) {
            uv *= a.yz;
        } else if (kind == 3u) {
            let radians = -a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        } else if (kind == 4u) {
            uv = float2(uv.x * a.y + uv.y * a.z + a.w,
                           uv.x * b.x + uv.y * b.y + b.z);
        }
    }
    return uv;
}
float2 additive_untransform_uv(float2 modified, Material m) {
    var uv = modified;
    let time = additive_time(m);
    for (var j = 0u; j < 4u; j = j + 1u) {
        if (j >= m.header.y) { break; }
        let i = m.header.y - 1u - j;
        let a = m.mods[i * 2u];
        let b = m.mods[i * 2u + 1u];
        let kind = uint(a.x + 0.5);
        if (kind == 1u) {
            let scroll = a.yz * time;
            uv -= scroll - floor(scroll);
        } else if (kind == 2u) {
            uv /= a.yz;
        } else if (kind == 3u) {
            let radians = a.y * time * 0.017453292519943295;
            let c = cos(radians);
            let sn = sin(radians);
            let p = uv - float2(0.5);
            uv = float2(p.x * c - p.y * sn, p.x * sn + p.y * c) + float2(0.5);
        } else if (kind == 4u) {
            let determinant = a.y * b.y - a.z * b.x;
            let p = uv - float2(a.w, b.z);
            uv = float2((p.x * b.y - p.y * a.z) / determinant,
                           (p.y * a.y - p.x * b.x) / determinant);
        }
    }
    return uv;
}



AdditiveVertexOut additive_vertex_output(VertexOut base, uint count) {
    var wp_out: AdditiveVertexOut = (AdditiveVertexOut)0;
    wp_out.clip_position = base.clip_position;
    wp_out.uv = base.uv;
    wp_out.color = base.color;
    wp_out.world_position = base.world_position;
    wp_out.world_normal = base.world_normal;
    wp_out.lightmap_uv = base.lightmap_uv;
    wp_out.shell_kind = base.shell_kind;
    wp_out.shell_coverage = base.shell_coverage;
    let raw_uv = additive_untransform_uv(base.uv, material);
    wp_out.additive_uv1 = additive_transform_uv(raw_uv, additive_stage1);
    wp_out.additive_uv2 = float2(0.0);
    if (count == 3u) {
        wp_out.additive_uv2 = additive_transform_uv(raw_uv, additive_stage2);
    }
    return wp_out;
}



float4 additive_stage_tint(Material m, float4 vertex_color, bool encoded_tint) {
    var color = float4(select(encoded_tint, float3(1.0), m.color.rgb), m.color.a);
    if ((m.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        color = float4(color.rgb * vertex_color.rgb, color.a);
    } else if ((m.header.z & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        color = float4(color.rgb * (float3(1.0) - vertex_color.rgb), color.a);
    }
    if ((m.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        color.a *= vertex_color.a;
    } else if ((m.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        color.a *= (1.0 - vertex_color.a);
    }
    if ((m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u) {
        let wave = rgb_wave_color(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        color = float4(float3(wave), color.a);
    }
    if ((m.header.z & MATERIAL_FLAG_ALPHA_WAVE) != 0u) {
        color.a = clamp(wave_value(m.wave_funcs.y, m.wave_alpha, additive_time(m)), 0.0, 1.0);
    }
    if ((m.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { color = float4(color.rgb * vertex_color.rgb, color.a); }
    return color;
}



float4 additive_weighted_sample(float4 texel, Material m, float4 vertex_color, float3 sky_gain, bool texel_encoded) {
    var wp_sample_value: float4 = (float4)0;
    if ((m.header.w & MATERIAL_FLAG_ENCODED_MODULATION) != 0u) {
        
        var encoded = texel.rgb;
        if (!texel_encoded) { encoded = legacy_rgb_encode(texel.rgb); }
        let tint = additive_stage_tint(m, vertex_color, false);
        wp_sample_value = float4(encoded * clamp(tint.rgb, float3(0.0), float3(1.0)), texel.a * tint.a);
        let sky = (m.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u;
        
        if (sky || !LEGACY_WORLD_ENCODED_BLEND) {
            wp_sample_value = float4(legacy_rgb_decode(wp_sample_value.rgb), wp_sample_value.a);
            if (sky) { wp_sample_value = float4(wp_sample_value.rgb * sky_gain, wp_sample_value.a); }
            if (LEGACY_WORLD_ENCODED_BLEND) { wp_sample_value = float4(legacy_rgb_encode(wp_sample_value.rgb), wp_sample_value.a); }
        }
    } else {
    var linear_texel = texel;
    if (texel_encoded) { linear_texel = float4(legacy_rgb_decode(texel.rgb), texel.a); }
    let encoded_tint = uses_legacy_constant_tint(m.header.w);
    wp_sample_value = legacy_constant_sample(linear_texel, m.color.rgb, encoded_tint) * additive_stage_tint(m, vertex_color, encoded_tint);
    if ((m.header.z & MATERIAL_FLAG_LEGACY_SRGB) != 0u) {
        let has_wave = (m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if (has_wave) {
            wave = rgb_wave_glow(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        }
        wp_sample_value = legacy_additive_source(wp_sample_value, wave, has_wave);
    }
    
    if ((m.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u) {
        wp_sample_value = float4(wp_sample_value.rgb * sky_gain, wp_sample_value.a);
    }
    if (LEGACY_WORLD_ENCODED_BLEND) {
        wp_sample_value = float4(legacy_rgb_encode(wp_sample_value.rgb), wp_sample_value.a);
    }
    }
    
    
    
    
    let weight = select((m.header.w & MATERIAL_FLAG_ADDITIVE_ONE) != 0u, 1.0, wp_sample_value.a);
    return float4(wp_sample_value.rgb * weight, wp_sample_value.a * weight);
}
float4 additive_fused_contributions(AdditiveVertexOut wp_input, uint count) {
    var overlay_sky_gain = float3(1.0);
    if (ENABLE_BAKED_SUN_RELIGHT && (!ENABLE_CLASSIC_RENDER_FLAGS || camera.render_flags.z == 0u)
        && wp_input.lightmap_uv.x >= 0.0 && (lighting_settings.baked_sun_debug_mode.w & (1u << 7u)) != 0u
        && ((material.header.w | additive_stage1.header.w | additive_stage2.header.w) & MATERIAL_FLAG_SKY_OVERLAY) != 0u) {
        overlay_sky_gain = relit_environment_overlay_gain(wp_input.lightmap_uv, wp_input.world_position, wp_input.world_normal);
    }
    let base = wp_sample(base_texture, base_sampler, vanilla_wake_uv(wp_input.uv, vanilla_wake_slope(wp_input.world_position, material.header.w, material.header.z, material.header.x)));
    var total = additive_weighted_sample(base, material, wp_input.color, overlay_sky_gain, encoded_modulation_stage());
    
    
    
    
    let uv1 = vanilla_wake_uv(wp_input.additive_uv1, vanilla_wake_slope(wp_input.world_position, additive_stage1.header.w, additive_stage1.header.z, additive_stage1.header.x));
    if ((additive_stage1.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
        total += additive_weighted_sample(wp_sample(sky_rt, additive_clamp_sampler, uv1), additive_stage1, wp_input.color, overlay_sky_gain, false);
    } else {
        total += additive_weighted_sample(wp_sample(sky_rt, detail_sampler, uv1), additive_stage1, wp_input.color, overlay_sky_gain, false);
    }
    if (count >= 3u) {
        let uv2 = vanilla_wake_uv(wp_input.additive_uv2, vanilla_wake_slope(wp_input.world_position, additive_stage2.header.w, additive_stage2.header.z, additive_stage2.header.x));
        if ((additive_stage2.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u) {
            total += additive_weighted_sample(wp_sample(sky_bk, additive_clamp_sampler, uv2), additive_stage2, wp_input.color, overlay_sky_gain, false);
        } else {
            total += additive_weighted_sample(wp_sample(sky_bk, detail_sampler, uv2), additive_stage2, wp_input.color, overlay_sky_gain, false);
        }
    }
    return total;
}



