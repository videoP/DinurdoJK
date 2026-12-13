

[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if (((camera.render_flags.y & (1u << 23u)) != 0u)) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    ))) {
        discard;
    }
    if (((material_flags_w() & MATERIAL_FLAG_GLASS) != 0u)) {
        let to_eye = normalize(camera.camera_pos_time.xyz - input.world_position);
        let facing = abs(dot(normalize(input.world_normal), to_eye));
        let f0 = clamp(material.ocean_color.a, 0.02, 0.18);
        let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
        return float4(lerp(float3(0.65), material.ocean_color.rgb, 0.35), 0.08 + 0.55 * fresnel);
    }
    let shaded = shade_surface(input);
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded; }
    if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        return shaded;
    }
    return legacy_rgb_output(apply_jump_shade(shaded, input.world_position));
}


[shader("fragment")]
float4 fs_main_legacy_fog(VertexOut input) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if (((camera.render_flags.y & (1u << 23u)) != 0u)) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    ))) {
        discard;
    }
    if (((material_flags_w() & MATERIAL_FLAG_GLASS) != 0u)) {
        let to_eye = normalize(camera.camera_pos_time.xyz - input.world_position);
        let facing = abs(dot(normalize(input.world_normal), to_eye));
        let f0 = clamp(material.ocean_color.a, 0.02, 0.18);
        let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
        return float4(lerp(float3(0.65), material.ocean_color.rgb, 0.35), 0.08 + 0.55 * fresnel);
    }
    let shaded = shade_surface(input);
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded; }
    if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        return shaded;
    }
    return legacy_rgb_output(apply_legacy_fog(apply_jump_shade(shaded, input.world_position), input.world_position));
}
