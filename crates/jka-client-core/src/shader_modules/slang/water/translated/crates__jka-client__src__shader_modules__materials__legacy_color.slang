// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/materials/legacy_color.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




float4 encoded_world_output(float4 color) {
    if (LEGACY_WORLD_ENCODED_BLEND) {
        return float4(legacy_rgb_encode(color.rgb), color.a);
    }
    return color;
}



float4 legacy_rgb_output(float4 color) {
    
    if ((material_flags() & MATERIAL_FLAG_LEGACY_SRGB) != 0u && !encoded_modulation_stage()) {
        let has_wave = (material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if (has_wave) {
            wave = rgb_wave_glow(material.wave_funcs.x, material.wave_rgb, shader_stage_time());
        }
        let source = legacy_additive_source(color, wave, has_wave);
        if (LEGACY_WORLD_ENCODED_BLEND) {
            return float4(legacy_rgb_encode(source.rgb), source.a);
        }
        return source;
    }
    return encoded_world_output(color);
}



bool uses_legacy_constant_tint(uint flags_w) {
    return LEGACY_WORLD_ENCODED_BLEND && !JK2_LEGACY_COLOR
        && (flags_w & MATERIAL_FLAG_LEGACY_CONSTANT_TINT) != 0u;
}



bool encoded_modulation_stage() {
    return (material_flags_w() & MATERIAL_FLAG_ENCODED_MODULATION) != 0u;
}



float4 legacy_encoded_modulate(float4 encoded_texel, float4 stage) {
    let rgb = encoded_texel.rgb * clamp(stage.rgb, float3(0.0), float3(1.0));
    return float4(legacy_rgb_decode(rgb), encoded_texel.a * stage.a);
}



float4 base_texel_linear(float4 texel) {
    if (encoded_modulation_stage()) {
        return float4(legacy_rgb_decode(texel.rgb), texel.a);
    }
    return texel;
}

float3 legacy_rgb_encode(float3 value) {
    let v = max(value, float3(0.0));
    return select(v <= float3(0.0031308), 12.92 * v, 1.055 * pow(v, float3(1.0 / 2.4)) - float3(0.055));
}
float3 legacy_rgb_decode(float3 value) {
    let v = max(value, float3(0.0));
    return select(v <= float3(0.04045), v / 12.92, pow((v + float3(0.055)) / 1.055, float3(2.4)));
}








float3 jk2_fast_encode(float3 linear) {
    let x = clamp(linear, float3(0.0), float3(1.0));
    let root = sqrt(x);
    let fourth = sqrt(root);
    let eighth = sqrt(fourth);
    let high = 0.662002687 * root + 0.684122060 * fourth
        - 0.323583601 * eighth - 0.022541147 * x;
    return select(x <= float3(0.0031308), 12.92 * x, high);
}
float3 jk2_fast_decode(float3 encoded) {
    let x = clamp(encoded, float3(0.0), float3(1.0));
    let high = 0.000945259493 + x * (0.032443209706 + x * (
        0.516486173775 + x * (0.700847650651 + x * (
        -0.409055501740 + x * (0.207285015737 - x * 0.048960661348)))));
    return select(x <= float3(0.04045), x / 12.92, high);
}
float3 implicit_lightmap_rgb(float3 diffuse, float3 lightmap) {
    if (JK2_LEGACY_COLOR) {
        return jk2_fast_decode(jk2_fast_encode(diffuse) * jk2_fast_encode(lightmap));
    }
    return diffuse * lightmap;
}



float4 classic_three_stage_rgb(VertexOut wp_input, float4 shaded_base) {
    let wake_uv = vanilla_wake_uv(wp_input.uv, vanilla_wake_slope(wp_input.world_position, material.header.w, material.header.z, material.header.x));
    
    let diffuse = wp_sample(base_texture, base_sampler, wake_uv).rgb;
    let lightmap = wp_sample(lightmap_texture, lightmap_sampler, wp_input.lightmap_uv).rgb;
    let overlay_sample = wp_sample(sky_rt, sky_sampler, wake_uv);
    
    let vertex_alpha = clamp(wp_input.color.a * overlay_sample.a, 0.0, 1.0);
    let encoded = lerp(legacy_rgb_encode(diffuse) * legacy_rgb_encode(lightmap), legacy_rgb_encode(overlay_sample.rgb), vertex_alpha);
    
    
    
    
    let original_base = diffuse * lightmap;
    let extra_lighting = (shaded_base.rgb - original_base) * (1.0 - vertex_alpha);
    return float4(max(legacy_rgb_decode(encoded) + extra_lighting,
        float3(0.0)), 1.0);
}



float4 competitive_one_stage(float2 uv) {
    let flat = (camera.render_flags.y & (1u << 25u)) != 0u;
    var sample_color = float4(1.0);
    if (!flat || ENABLE_ALPHA_TEST) {
        sample_color = base_texel_linear(wp_sample(base_texture, base_sampler, uv));
    }
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(sample_color.a * material.color.a)) {
        discard;
    }
    if (flat) {
        return float4(0.72, 0.78, 0.81, 1.0);
    }
    return float4(sample_color.rgb, sample_color.a * material.color.a);
}





float4 competitive_one_stage_lit(float2 uv, float2 lm_uv, float4 vertex_color) {
    let texel = base_texel_linear(wp_sample(base_texture, base_sampler, uv));
    let alpha = texel.a * material.color.a;
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(alpha)) {
        discard;
    }
    let classic = select(ENABLE_CLASSIC_RENDER_FLAGS, camera.render_flags.z, 0u);
    let fullbright = (classic & CLASSIC_FULLBRIGHT) != 0u;
    let vertex_lit = (classic & CLASSIC_VERTEX_LIGHT) != 0u;
    let debug_lightmap = (classic & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let flags = material_flags();
    let has_lightmap = (flags & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u;
    var light = float3(1.0);
    if (!fullbright) {
        if (vertex_lit) {
            light = select(debug_lightmap, float3(1.0), vertex_color.rgb);
        } else if (has_lightmap && lm_uv.x >= 0.0) {
            light = wp_sample(lightmap_texture, lightmap_sampler, lm_uv).rgb;
        } else if ((flags & MATERIAL_FLAG_VERTEX_LIT) != 0u) {
            
            light = vertex_color.rgb;
        }
    }
    
    
    
    let source_is_lightmap = (flags & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    if (debug_lightmap) {
        return float4(light, alpha);
    }
    return float4(texel.rgb * select(source_is_lightmap, float3(1.0), light), alpha);
}



float4 legacy_constant_sample(float4 texel, float3 rgb, bool encoded_tint) {
    if (encoded_tint) {
        let tint = floor(clamp(rgb, float3(0.0), float3(1.0)) * 255.0) / 255.0;
        return float4(legacy_rgb_decode(legacy_rgb_encode(texel.rgb) * tint), texel.a);
    }
    return texel;
}



