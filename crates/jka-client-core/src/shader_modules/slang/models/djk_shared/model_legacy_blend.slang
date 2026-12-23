// Shared model family: model legacy blend.
#include "model_color_transfer.slang"

float4 legacy_effect_source(float4 tex, float4 tint) {
    if (LEGACY_ENCODED_BLEND || any(tint.rgb < float3(0.0))) {
        // Negative tint: byte-product entity light (model_light_color.slang).
        return float4(legacy_effect_decode(legacy_effect_encode(tex.rgb) * abs(tint.rgb)), tex.a*tint.a);
    }
    return tex * tint;
}

float4 legacy_effect_output(float4 color) {
    if (LEGACY_ENCODED_BLEND) { return float4(legacy_effect_encode(color.rgb), color.a); }
    return color;
}
#if !DJK_MODEL_SKINNED

float legacy_blob_alpha(float alpha) {
    return 1.0 - pow(1.0 - clamp(alpha, 0.0, 1.0), 2.2);
}
#endif

[shader("fragment")]
float4 fs_unlit(VertexOut input) : SV_Target0 {
    let tex = base_texture.Sample(base_sampler, input.uv);
    if (is_disintegration(input.color.a)) {
        return disintegration_burn_color(
            fogged(float4(tex.rgb * abs(input.color.rgb), tex.a),
                input.world_position, false),
            input.color.a, input.world_position, input.predator_local);
    }
#if !DJK_MODEL_SKINNED
    if (input.legacy_blob > 0.5) {

        let alpha = legacy_blob_alpha(tex.a * input.color.a);
        return fogged(float4(tex.rgb * abs(input.color.rgb), alpha), input.world_position, false);
    }
#endif
    return legacy_effect_output(fogged(legacy_effect_source(tex, input.color), input.world_position, false));
}

[shader("fragment")]
float4 fs_unlit_fog_black(VertexOut input) : SV_Target0 {
    let tex = base_texture.Sample(base_sampler, input.uv);
    return legacy_effect_output(fogged(legacy_effect_source(tex, input.color), input.world_position, true));
}
