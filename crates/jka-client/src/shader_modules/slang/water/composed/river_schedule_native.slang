// WP04 source candidate, offline assembled before translation.
// Storage-specific prelude from river_storage.rs
#include "../translated/wp04_compat.slang"

[[vk::binding(4, 0)]] StructuredBuffer<float> history : register(t4, space0);
[[vk::binding(6, 0)]] StructuredBuffer<float4> normals : register(t6, space0);
bool history_rests(uint i, float bed) { return history[i] == bed; }
bool normal_rests(uint i) { return all(normals[i] == float4(0.0, 0.0, 1.0, 0.0)); }
#include "djk_shared/interface__Schedule_dcced5c0713c.slang"
#include "djk_shared/helpers__declarations_54c6dead9494.slang"

groupshared Atomic<uint> group_dirty;
#include "djk_shared/helpers__classify_tiles_d026b0c6f501.slang"


