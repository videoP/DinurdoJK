

[shader("vertex")]
VertexOut vs_move(VertexIn input, uint instance_index : SV_InstanceID) {
return world_vertex(moved_shader_input(input), instance_index, 0xffffffffu);
}


[shader("vertex")]
VertexOut vs_move_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return world_vertex(moved_shader_input(input), instance_index, legacy_dlight_surface_id);
}
