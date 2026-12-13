

AdditiveVertexOut additive_vertex_output(VertexOut base, uint count) {
AdditiveVertexOut djk_out = (AdditiveVertexOut)0;
    djk_out.clip_position = base.clip_position;
    djk_out.uv = base.uv;
    djk_out.color = base.color;
    djk_out.world_position = base.world_position;
    djk_out.world_normal = base.world_normal;
    djk_out.lightmap_uv = base.lightmap_uv;
    djk_out.shell_kind = base.shell_kind;
    djk_out.shell_coverage = base.shell_coverage;
    let raw_uv = additive_untransform_uv(base.uv, djk_value_material());
    djk_out.additive_uv1 = additive_transform_uv(raw_uv, djk_value_additive_stage1());
    djk_out.additive_uv2 = float2(0.0);
    if ((count == 3u)) {
        djk_out.additive_uv2 = additive_transform_uv(raw_uv, djk_value_additive_stage2());
    }
    return djk_out;
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused2(VertexIn input, uint instance_index : SV_InstanceID) {
return additive_vertex_output(world_vertex(input, instance_index, 0xffffffffu), 2u);
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused3(VertexIn input, uint instance_index : SV_InstanceID) {
return additive_vertex_output(world_vertex(input, instance_index, 0xffffffffu), 3u);
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused2_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return additive_vertex_output(world_vertex(input, instance_index, legacy_dlight_surface_id), 2u);
}


[shader("vertex")]
AdditiveVertexOut vs_additive_fused3_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID) {
return additive_vertex_output(world_vertex(input, instance_index, legacy_dlight_surface_id), 3u);
}
