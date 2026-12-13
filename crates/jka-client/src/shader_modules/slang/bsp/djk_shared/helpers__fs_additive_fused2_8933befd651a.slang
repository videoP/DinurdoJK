

[shader("fragment")]
float4 fs_additive_fused2(AdditiveVertexOut input) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(),
        input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)))) { discard; }
    return additive_fused_contributions(input, 2u);
}


[shader("fragment")]
float4 fs_additive_fused3(AdditiveVertexOut input) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy, (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)))) { discard; }
    return additive_fused_contributions(input, 3u);
}
