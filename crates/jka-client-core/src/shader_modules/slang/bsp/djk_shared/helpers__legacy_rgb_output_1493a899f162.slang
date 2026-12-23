

float4 legacy_rgb_output(float4 color) {
if (((material_flags() & MATERIAL_FLAG_LEGACY_SRGB) != 0u && !encoded_modulation_stage())) {
        let has_wave = (material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u && !jk2_encoded_wave();
        var wave = 1.0;
        if ((has_wave)) {
            wave = rgb_wave_glow(material.wave_funcs.x, material.wave_rgb, shader_stage_time());
        }
        let source = legacy_additive_source(color, wave, has_wave);
        if ((LEGACY_WORLD_ENCODED_BLEND)) {
            return float4(legacy_rgb_encode(source.rgb), source.a);
        }
        return source;
    }
    return encoded_world_output(color);
}
