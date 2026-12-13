
VertexOut sky_vertex(VertexIn input, uint instance_index, uint legacy_dlight_surface_id) {
    var output = world_vertex(input, instance_index, legacy_dlight_surface_id);
    output.clip_position.z = 0.0;
    return output;
}
