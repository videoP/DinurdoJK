// WP04 source candidate, offline assembled before translation.
// Storage-specific prelude from river_storage.rs
#include "../translated/wp04_compat.slang"

[[vk::binding(6, 0)]] StructuredBuffer<uint> normals : register(t6, space0);
bool history_rests(uint i, float bed) { return true; }
bool normal_rests(uint i) { return normals[i] == 0u; }
#include "djk_shared/interface__Schedule_dcced5c0713c.slang"
#include "djk_shared/helpers__declarations_54c6dead9494.slang"

groupshared Atomic<uint> group_dirty;
#include "djk_shared/helpers__classify_tiles_d026b0c6f501.slang"


