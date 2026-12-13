

float additive_time(Material m) {
let elapsed = camera.camera_pos_time.w - m.params.w;
    return djk_select(elapsed, min(elapsed, m.vector_t.w), m.vector_t.w > 0.0);
}
