

float rgb_wave_color(uint func, float4 p, float time) {
let g = rgb_wave_glow(func, p, time);
    if ((jk2_encoded_wave())) {
        return djk_select(pow((g + 0.055) / 1.055, 2.4), g / 12.92, g <= 0.04045);
    }
    return g;
}


float shader_stage_time() {
let elapsed = camera.camera_pos_time.w - material.params.w;
    return djk_select(elapsed, min(elapsed, material.vector_t.w), material.vector_t.w > 0.0);
}
