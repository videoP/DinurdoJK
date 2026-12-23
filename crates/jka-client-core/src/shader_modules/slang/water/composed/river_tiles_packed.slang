// WP04 source candidate, offline assembled before translation.
// Storage-specific prelude from river_storage.rs
#include "../translated/wp04_compat.slang"

[[vk::binding(7, 0)]] RWStructuredBuffer<uint> commit_normals : register(u7, space0);
[[vk::binding(12, 0)]] StructuredBuffer<uint> window_pool_normals : register(t12, space0);
void commit_store_history(uint i, float bottom) {}
void commit_store_rest_normal(uint i) { commit_normals[i] = 0u; }
float4 window_pool_normal(uint i) { return float4(river_unpack_normal(window_pool_normals[i]), 0.0); }
#include "djk_shared/water__river_pack_normal_91df1ba6f483.slang"







uint pool_index(uint slot, uint tile, uint2 lane) {
    return slot * tile * tile + lane.y * tile + lane.x;
}
#include "djk_shared/interface__Commit_65776ad4bc01.slang"
[[vk::binding(1, 0)]] Texture2DArray<float4> depths : register(t1, space0);
#include "djk_shared/screen__capture_depth_01c12e0cfc69.slang"


