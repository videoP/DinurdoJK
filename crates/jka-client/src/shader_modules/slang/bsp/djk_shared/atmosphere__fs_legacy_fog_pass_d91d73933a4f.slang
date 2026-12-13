

[shader("fragment")]
float4 fs_legacy_fog_pass(VertexOut input, bool _front : SV_IsFrontFace) : SV_Target0 {
if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        discard;
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    ))) {
        discard;
    }
    let fog = legacy_separate_fog(input.world_position);
    
    if ((legacy_fog.values.w >= 1.5)) {
        return encoded_world_output(legacy_fog_dither_alpha(fog, input.clip_position.xy));
    }
    return encoded_world_output(fog);
}
