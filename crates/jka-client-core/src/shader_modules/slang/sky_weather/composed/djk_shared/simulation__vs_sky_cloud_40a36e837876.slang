
[shader("vertex")]
SkyCloudOut vs_sky_cloud(uint vertex_index : SV_VertexID, uint face : SV_InstanceID) {
    let corners = make_DjkArray_uint2_6(
        uint2(0u, 0u), uint2(1u, 0u), uint2(1u, 1u),
        uint2(0u, 0u), uint2(1u, 1u), uint2(0u, 1u));
    let cell = vertex_index / 6u;
    let grid = uint2(cell % 8u, cell / 8u) + corners[vertex_index % 6u];
    let p = float(grid.x) * 0.25 - 1.0;
    let q = float(grid.y) * 0.25 - 1.0;
    let d = sky_box_direction(face, p, q);
    SkyCloudOut djk_out = {};
    djk_out.clip_position = sky_box_clip(d);
    djk_out.uv = apply_tc_mods(sky_cloud_uv(d, material.params.z), float3(0.0));

    djk_out.color = sky_cloud_stage_color(float4(1.0));
    djk_out.direction_z = d.z;
    return djk_out;
}
