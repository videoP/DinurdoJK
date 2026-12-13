

float4 hybrid_rendered_mesh_debug(VertexOut input) {
let delta = input.world_position.y - camera.camera_pos_time.y;
    if ((abs(delta) <= 8.0)) { return float4(1.0, 0.82, 0.02, 1.0); }
    if ((delta > 0.0)) { return float4(0.02, 0.92, 0.19, 1.0); }
    return float4(0.98, 0.08, 0.08, 1.0);
}
