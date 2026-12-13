

[shader("vertex")]
VertexOut vs_autosprite(VertexIn input, uint instance_index : SV_InstanceID) {
return world_vertex(autosprite_input(input), instance_index, 0xffffffffu);
}


[shader("vertex")]
VertexOut vs_autosprite_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return world_vertex(autosprite_input(input), instance_index, legacy_dlight_surface_id);
}


[shader("vertex")]
VertexOut vs_autosprite2(VertexIn input, uint instance_index : SV_InstanceID) {
return world_vertex(autosprite2_input(input), instance_index, 0xffffffffu);
}


[shader("vertex")]
VertexOut vs_autosprite2_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return world_vertex(autosprite2_input(input), instance_index, legacy_dlight_surface_id);
}
