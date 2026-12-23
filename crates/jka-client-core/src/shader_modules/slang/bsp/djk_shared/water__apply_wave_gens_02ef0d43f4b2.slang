

float4 apply_wave_gens(float4 color) {
var djk_out = color;
    let time = shader_stage_time();
    if (((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u)) {
        let g = rgb_wave_color(material.wave_funcs.x, material.wave_rgb, time);
        djk_out = float4(float3(g), djk_out.a);
    }
    if (((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u)) {
        djk_out.a = clamp(wave_value(material.wave_funcs.y, material.wave_alpha, time), 0.0, 1.0);
    }
    return djk_out;
}
