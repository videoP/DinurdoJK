

[shader("vertex")]
VertexOut vs_main(VertexIn input, uint instance_index : SV_InstanceID, uint vertex_index : SV_VertexID) {
var output=world_vertex(input, instance_index, 0xffffffffu);
    if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5)) {
        output.sky_dir_ao=float4(material_gi_vertex_coord(vertex_index,instance_index),output.sky_dir_ao.w);
    }
    return output;
}


[shader("vertex")]
VertexOut vs_main_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID, uint vertex_index : SV_VertexID) {
var output=world_vertex(input, instance_index, legacy_dlight_surface_id);
    if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5)) {
        output.sky_dir_ao=float4(material_gi_vertex_coord(vertex_index,instance_index),output.sky_dir_ao.w);
    }
    return output;
}
