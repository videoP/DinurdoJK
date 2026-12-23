// Sparse pool storage, r_riverStorageMode 1 (not Unreal; appended after
// shallow_sparse.wgsl). Two buffers are derived instead of stored:
// - PreSim bottom history. A committed bed never changes (moving-body stamps
//   rewrite only collider and collision velocity), so after the first solver
//   frame PrevBottomContour equals BottomContour. The first frame reads the
//   Niagara reset zero through tiles.counts.y, which the host clears once
//   that frame is encoded. Tiles committed later (TileInit) start at bed.
// - WaterInfo. Simulation-first rivers have a dry WaterInfo: always zero.
// The host never dispatches snapshot_bottom in this mode.

[[vk::binding(6, 0)]] RWStructuredBuffer<float4> output_normals : register(u6, space0);

uint djk_length_output_normals() { uint n, stride; output_normals.GetDimensions(n,stride); return n; }

float previous_bottom_at(uint i) {
    return djk_select(geometry[i].x, 0.0, tiles.counts.y != 0u);
}

void store_previous_bottom(uint i, float bottom) {

}

float4 water_info_at(uint i) {
    return float4(0.0);
}

void store_normal(uint i, float3 normal) {
    output_normals[i] = float4(normal, 0.0);
}
