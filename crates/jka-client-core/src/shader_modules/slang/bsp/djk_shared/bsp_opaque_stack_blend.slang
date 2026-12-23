// Opaque stack (DrawBatch::opaque_stack): blended stages folded into the opaque
// draw below them. Each keeps its own uniform; deform_move_vector, unused by a
// stage that never moves, holds [source factor, destination factor, heat stage].
// Codes: 0 zero, 1 one, 2/3 source color, 4/5 source alpha, 6/7 destination
// color, odd codes from 3 being one minus the value.
float3 opaque_stack_factor(float code, float4 source, float3 destination) {
    if (code < 0.5) { return float3(0.0); }
    if (code < 1.5) { return float3(1.0); }
    if (code < 2.5) { return source.rgb; }
    if (code < 3.5) { return float3(1.0) - source.rgb; }
    if (code < 4.5) { return float3(source.a); }
    if (code < 5.5) { return float3(1.0 - source.a); }
    let covered = clamp(destination, float3(0.0), float3(1.0));
    if (code < 6.5) { return covered; }
    return float3(1.0) - covered;
}

// Applies one authored stage to the encoded destination, as the framebuffer
// blend of its own draw would. `texel` is the decoded sample; `sky` scales the
// stage by the relit sky's gain (MATERIAL_FLAG_SKY_OVERLAY).
float3 opaque_stack_blend(float3 destination, float4 texel, Material m, float4 vertex_color, bool sky, float3 sky_gain) {
    let tint = additive_stage_tint(m, vertex_color, false);
    float3 rgb = float3(0.0);
    if ((m.header.w & MATERIAL_FLAG_ENCODED_MODULATION) != 0u) {
        rgb = legacy_rgb_encode(texel.rgb) * clamp(tint.rgb, float3(0.0), float3(1.0));
    } else {
        rgb = legacy_rgb_encode(texel.rgb * tint.rgb);
    }
    if (sky) {
        rgb = legacy_rgb_encode(legacy_rgb_decode(rgb) * sky_gain);
    }
    let source = clamp(float4(rgb, texel.a * tint.a), float4(0.0), float4(1.0));
    return max(source.rgb * opaque_stack_factor(m.deform_move_vector.x, source, destination)
        + destination * opaque_stack_factor(m.deform_move_vector.y, source, destination), float3(0.0));
}
