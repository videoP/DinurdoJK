

[shader("fragment")]
float4 fs_additive_fused2(AdditiveVertexOut input, bool front : SV_IsFrontFace) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(),
        input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)))) { discard; }
    return additive_fused_contributions(input, 2u);
}


[shader("fragment")]
float4 fs_additive_fused3(AdditiveVertexOut input, bool front : SV_IsFrontFace) : SV_Target0 {
if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy, (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)))) { discard; }
    return additive_fused_contributions(input, 3u);
}


float4 promoted_glass(VertexOut input, bool front) {
let to_eye = normalize(camera.camera_pos_time.xyz - input.world_position);
    let facing = abs(dot(normalize(input.world_normal), to_eye));
    let f0 = clamp(material.ocean_color.a, 0.02, 0.18);
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
    return float4(lerp(float3(0.65), material.ocean_color.rgb, 0.35), 0.08 + 0.55 * fresnel);
}
