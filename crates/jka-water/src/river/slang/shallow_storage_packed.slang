// Sparse pool storage, r_riverStorageMode 2 (not Unreal): mode 1 plus
// ComputeNormals output packed to one octahedral 2x16 snorm word per cell
// (normal_codec.wgsl). Normals are presentation-only; no stage reads them.
// See shallow_storage_lean.wgsl for the derived history and WaterInfo.

[[vk::binding(6, 0)]] RWStructuredBuffer<uint> output_normals : register(u6, space0);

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
    output_normals[i] = river_pack_normal(normal);
}
