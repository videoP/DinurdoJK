// Shared model family: classic entity light x texture.

// rd-vanilla multiplies texture bytes by RB_CalcDiffuseColor bytes. Negative rgb
// marks such light (renderer/models/types.rs apply_classic_light): the product
// is taken in display space, then decoded. Positive rgb is a linear multiplier.
float3 model_light_texture(float3 tex, float3 color) {
    if (any(color < float3(0.0))) {
        return legacy_effect_decode(legacy_effect_encode(tex) * abs(color));
    }
    return tex * color;
}

float4 model_lit_surface(VertexOut input, float4 tex, float alpha) {
    if (any(input.color.rgb < float3(0.0))) {
        return lit_color(input.normal, input.world_position, float4(model_light_texture(tex.rgb, input.color.rgb), tex.a))
            * float4(1.0, 1.0, 1.0, alpha);
    }
    return lit_color(input.normal, input.world_position, tex) * float4(input.color.rgb, alpha);
}
