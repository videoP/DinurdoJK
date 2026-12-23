

float4 additive_weighted_sample(float4 texel, Material m, float4 vertex_color, float3 sky_gain, bool texel_encoded) {
float4 djk_sample = (float4)0;
    if (((m.header.w & MATERIAL_FLAG_ENCODED_MODULATION) != 0u)) {
        
        var encoded = texel.rgb;
        if ((!texel_encoded)) { encoded = legacy_rgb_encode(texel.rgb); }
        let tint = additive_stage_tint(m, vertex_color, false);
        djk_sample = float4(encoded * clamp(tint.rgb, float3(0.0), float3(1.0)), texel.a * tint.a);
        let sky = (m.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u;
        
        if ((sky || !LEGACY_WORLD_ENCODED_BLEND)) {
            djk_sample = float4(legacy_rgb_decode(djk_sample.rgb), djk_sample.a);
            if ((sky)) { djk_sample = float4(djk_sample.rgb * sky_gain, djk_sample.a); }
            if ((LEGACY_WORLD_ENCODED_BLEND)) { djk_sample = float4(legacy_rgb_encode(djk_sample.rgb), djk_sample.a); }
        }
    } else {
    var linear_texel = texel;
    if ((texel_encoded)) { linear_texel = float4(legacy_rgb_decode(texel.rgb), texel.a); }
    let encoded_tint = uses_legacy_constant_tint(m.header.w);
    djk_sample = legacy_constant_sample(linear_texel, m.color.rgb, encoded_tint) * additive_stage_tint(m, vertex_color, encoded_tint);
    if (((m.header.z & MATERIAL_FLAG_LEGACY_SRGB) != 0u)) {
        let has_wave = (m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if ((has_wave)) {
            wave = rgb_wave_glow(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        }
        djk_sample = legacy_additive_source(djk_sample, wave, has_wave);
    }
    
    if ((m.header.w & MATERIAL_FLAG_SKY_OVERLAY) != 0u) {
        djk_sample = float4(djk_sample.rgb * sky_gain, djk_sample.a);
    }
    if ((LEGACY_WORLD_ENCODED_BLEND)) {
        djk_sample = float4(legacy_rgb_encode(djk_sample.rgb), djk_sample.a);
    }
    }
    
    
    
    
    let weight = djk_select(djk_sample.a, 1.0, (m.header.w & MATERIAL_FLAG_ADDITIVE_ONE) != 0u);
    return float4(djk_sample.rgb * weight, djk_sample.a * weight);
}


float4 additive_fused_contributions(AdditiveVertexOut input, uint count) {
var overlay_sky_gain = float3(1.0);
    if ((ENABLE_BAKED_SUN_RELIGHT && (!ENABLE_CLASSIC_RENDER_FLAGS || camera.render_flags.z == 0u)
        && input.lightmap_uv.x >= 0.0 && (lighting_settings.baked_sun_debug_mode.w & (1u << 7u)) != 0u
        && ((material.header.w | additive_stage1.header.w | additive_stage2.header.w) & MATERIAL_FLAG_SKY_OVERLAY) != 0u)) {
        overlay_sky_gain = relit_environment_overlay_gain(input.lightmap_uv, input.world_position, input.world_normal);
    }
    let base = textureSample(base_texture, base_sampler, vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x)));
    var total = additive_weighted_sample(base, djk_value_material(), input.color, overlay_sky_gain, encoded_modulation_stage());
    
    
    
    
    let uv1 = vanilla_wake_uv(input.additive_uv1, vanilla_wake_slope(input.world_position, additive_stage1.header.w, additive_stage1.header.z, additive_stage1.header.x));
    if (((additive_stage1.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u)) {
        total += additive_weighted_sample(textureSample(sky_rt, additive_clamp_sampler, uv1), djk_value_additive_stage1(), input.color, overlay_sky_gain, false);
    } else {
        total += additive_weighted_sample(textureSample(sky_rt, detail_sampler, uv1), djk_value_additive_stage1(), input.color, overlay_sky_gain, false);
    }
    if ((count >= 3u)) {
        let uv2 = vanilla_wake_uv(input.additive_uv2, vanilla_wake_slope(input.world_position, additive_stage2.header.w, additive_stage2.header.z, additive_stage2.header.x));
        if (((additive_stage2.header.w & MATERIAL_FLAG_ADDITIVE_CLAMP) != 0u)) {
            total += additive_weighted_sample(textureSample(sky_bk, additive_clamp_sampler, uv2), djk_value_additive_stage2(), input.color, overlay_sky_gain, false);
        } else {
            total += additive_weighted_sample(textureSample(sky_bk, detail_sampler, uv2), djk_value_additive_stage2(), input.color, overlay_sky_gain, false);
        }
    }
    return total;
}
