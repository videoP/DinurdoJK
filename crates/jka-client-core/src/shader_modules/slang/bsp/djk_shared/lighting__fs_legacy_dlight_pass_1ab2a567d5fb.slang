

[shader("fragment")]
float4 fs_legacy_dlight_pass(VertexOut input, bool _front : SV_IsFrontFace) : SV_Target0 {
if ((input.legacy_dlight_bits == 0u || (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) == 0u || camera.render_flags.x != 0u)) {
        discard;
    }

    
    
    
    
    var contribution = openjk_projected_dlight_contribution(input);
    if ((dot(contribution, contribution) <= 1.0e-12)) {
        discard;
    }

    
    
    
    if ((ENABLE_LEGACY_FOG && !(ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        contribution *= 1.0 - legacy_separate_fog(input.world_position).a;
    }
    return float4(contribution, 0.0);
}
