
// Common.ush ComputeDepthFromZSlice.
float nv_depth_from_zslice(float zslice) {
    return (exp2(zslice / nv.grid_z.z) - nv.grid_z.y) / nv.grid_z.x;
}

// HeightFogCommon.ush ComputeNormalizedZSliceFromDepth.
float nv_normalized_zslice(float scene_depth) {
    return log2(scene_depth * nv.grid_z.x + nv.grid_z.y) * nv.grid_z.z / float(nv.grid.z);
}

// VolumetricFog.usf ComputeCellTranslatedWorldPosition. SceneDepth is view
// depth; the position lies on the unjittered ray through the cell's NDC.
float3 nv_cell_world(float3 grid_coordinate, float3 cell_offset) {
    let volume_uv = (grid_coordinate.xy + cell_offset.xy) / float2(nv.grid.xy);
    let scene_depth = nv_depth_from_zslice(max(grid_coordinate.z + cell_offset.z, 0.0));
    let ray = nv_world_ray(volume_uv);
    return nv.view.xyz + ray * (scene_depth / dot(ray, nv_forward()));
}
