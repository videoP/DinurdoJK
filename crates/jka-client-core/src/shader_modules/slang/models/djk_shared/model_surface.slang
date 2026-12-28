// Shared model family: model surface.

// Ordinary and encoded variants share this material/coverage path. The
// encoded entry applies its legacy transfer after masked_color returns.
float4 model_surface_color(VertexOut input, float4 tex) {
#if DJK_ENABLE_TIDEWATER_LIGHTING
    twModelExcluded = input.tw_excluded != 0u;
    twModelPixel = input.clip_position.xy;
#endif
    var lit = studio_light_color(shaded_color(input, tex), forward_light_albedo(input, tex), input.normal, input.world_position);
#if DJK_ENABLE_TIDEWATER_LIGHTING
    lit.rgb += forward_light_albedo(input, tex).rgb * twModelLamp(input.world_position, input.normal);
#endif
    return fogged(
        model_wet_color_with_water(lit, input.normal, input.world_position, immersion_wetness(input)),
        input.world_position,
        false
    );
}
#if !DJK_MODEL_ENCODED

[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
    let tex = base_texture.Sample(base_sampler, input.uv);
    return model_capture_alpha(model_surface_color(input, tex));
}
#endif

float4 masked_color(VertexOut input, bool authored_stage) {
    let tex = base_texture.Sample(base_sampler, input.uv);
    if (is_disintegration(input.color.a)) {
        twModelExcluded = true;
        if (tex.a < 0.5) { discard; }
        let lit = fogged(
            model_wet_color_with_water(studio_light_color(disintegration_shaded_color(input, tex), tex * float4(abs(input.color.rgb), 1.0), input.normal, input.world_position), input.normal, input.world_position, 0.0),
            input.world_position, false);
        return disintegration_body_color(lit, input.color.a,
            input.world_position, input.predator_local);
    }
    let coverage = select(authored_stage, tex.a * input.color.a, tex.a);
    if (coverage < 0.5) { discard; }
    return model_capture_alpha(model_surface_color(input, tex));
}
#if !DJK_MODEL_ENCODED

[shader("fragment")]
float4 fs_mask(VertexOut input) : SV_Target0 {
    return masked_color(input, false);
}
#endif

[shader("fragment")]
float4 fs_stage_mask_blend(VertexOut input) : SV_Target0 {
    return legacy_effect_output(masked_color(input, true));
}
