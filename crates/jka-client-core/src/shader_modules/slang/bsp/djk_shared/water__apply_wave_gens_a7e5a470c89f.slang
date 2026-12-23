
float4 apply_wave_gens(float4 color) {
var djk_out = color;
if ((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u) { djk_out = float4(generated_wave_color.rgb, djk_out.a); }
if ((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u) { djk_out.a = generated_wave_color.a; }
return djk_out;
}
