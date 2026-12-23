

float4 additive_stage_tint(Material m, float4 vertex_color, bool encoded_tint) {
var color = float4(djk_select(m.color.rgb, float3(1.0), encoded_tint), m.color.a);
    if (((m.header.z & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
        color = float4(color.rgb * vertex_color.rgb, color.a);
    } else if (((m.header.z & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u)) {
        color = float4(color.rgb * (float3(1.0) - vertex_color.rgb), color.a);
    }
    if (((m.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        color.a *= vertex_color.a;
    } else if (((m.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        color.a *= (1.0 - vertex_color.a);
    }
    if (((m.header.z & MATERIAL_FLAG_RGB_WAVE) != 0u)) {
        let wave = rgb_wave_color(m.wave_funcs.x, m.wave_rgb, additive_time(m));
        color = float4(float3(wave), color.a);
    }
    if (((m.header.z & MATERIAL_FLAG_ALPHA_WAVE) != 0u)) {
        color.a = clamp(wave_value(m.wave_funcs.y, m.wave_alpha, additive_time(m)), 0.0, 1.0);
    }
    if (((m.header.w & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { color = float4(color.rgb * vertex_color.rgb, color.a); }
    return color;
}
