

[shader("fragment")]
float4 fs_world_minimal(MinimalVertexOut input) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if (((camera.render_flags.y & (1u << 23u)) != 0u)) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    let encoded_tint = uses_legacy_constant_tint(material.header.w);
    var stage_color = float4(djk_select(material.color.rgb, float3(1.0), encoded_tint), material.color.a);
    if (((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
        stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a);
    } else if (((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u)) {
        stage_color = float4(stage_color.rgb * (float3(1.0) - input.color.rgb), stage_color.a);
    }
    if (((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * input.color.a;
    } else if (((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * (1.0 - input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
    if (((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a); }
    let wake_slope = vanilla_wake_slope(input.world_ao.xyz, material_flags_w(), material_flags(), material_tc_gen());
    var source_sample = textureSample(base_texture, base_sampler, vanilla_wake_uv(input.uv, wake_slope));
    
    
    if (((material_flags() & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u)) { source_sample.a = 1.0; }
    // The water's light on the lighting term; flat normal from screen
    // derivatives, taken before any material branch so they stay uniform.
    var minimal_caustic = float3(0.0);
    var minimal_bed = 1.0;
    if (ENABLE_WATER_CAUSTICS) {
        let caustic_p = input.world_ao.xyz;
        var caustic_n = cross(ddx(caustic_p), ddy(caustic_p));
        if (dot(caustic_n, camera.camera_pos_time.xyz - caustic_p) < 0.0) { caustic_n = -caustic_n; }
        water_caustic_prepare(caustic_p);
        minimal_caustic = water_caustic_light(caustic_p, caustic_n);
        minimal_bed = water_caustic_bed(caustic_p, caustic_n);
        if (((material_flags() & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0)) {
            source_sample = float4(source_sample.rgb * minimal_bed + minimal_caustic, source_sample.a);
        } else if (((material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
            stage_color = float4(stage_color.rgb * minimal_bed + minimal_caustic, stage_color.a);
        }
    }
    float4 base = (float4)0;
    if ((encoded_modulation_stage())) {
        base = legacy_encoded_modulate(source_sample, stage_color);
    } else {
        base = legacy_constant_sample(source_sample, material.color.rgb, encoded_tint) * stage_color;
    }
    let mask_alpha = djk_select(base.a, source_sample.a * material.color.a,
        (material_flags() & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if ((ENABLE_ALPHA_TEST && material_alpha_rejects(mask_alpha))) {
        discard;
    }
    if (((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0)) {
        let lightmap_color = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv).rgb * minimal_bed + minimal_caustic;
        base = float4(implicit_lightmap_rgb(base.rgb, lightmap_color), base.a);
    }
    if (ENABLE_FORWARD_CLOUD_SHADOWS) {
        // Cloud shadow on the lighting term; flat normal from screen derivatives,
        // computed outside the material branch so the derivatives stay uniform.
        let cloud_p = input.world_ao.xyz;
        var cloud_n = cross(ddx(cloud_p), ddy(cloud_p));
        if (dot(cloud_n, camera.camera_pos_time.xyz - cloud_p) < 0.0) { cloud_n = -cloud_n; }
        if ((((material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP)) != 0u && input.lightmap_uv.x >= 0.0)
            || ((material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u))) {
            base = float4(base.rgb * forward_cloud_gain(cloud_p, cloud_n), base.a);
        }
    }
    if ((ENABLE_STATIC_BSP_AO && (camera.render_flags.y & 1u) != 0u
        && (material_tc_gen() == 1u || (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u || (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u))) {
        base = float4(base.rgb * static_ao_visibility(input.world_ao.w, input.static_ao_uv), base.a);
    }
    var result = apply_jump_shade(base, input.world_ao.xyz);
    if ((ENABLE_LEGACY_FOG)) {
        result = apply_legacy_fog(result, input.world_ao.xyz);
    }
    return legacy_rgb_output(result);
}
