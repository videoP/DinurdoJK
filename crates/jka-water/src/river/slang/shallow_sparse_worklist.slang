// Sparse tile schedule invocation (B, r_riverTileSchedule 1/2). Not an Unreal
// system. Replaces shallow_sparse_slots.wgsl: one workgroup layer per entry of
// a GPU-built slot worklist, dispatched indirectly with z = entry count
// (jka-river river_tile_schedule.wgsl). Stage arithmetic, addressing and the
// edge policy are unchanged; only which resident slots run differs.

[[vk::binding(0, 1)]] StructuredBuffer<uint> worklist : register(t0, space1);

uint djk_length_worklist() { uint n, stride; worklist.GetDimensions(n,stride); return n; }

int2 invocation_cell(uint3 id) {
    return slot_tiles[worklist[id.z]] * int(tiles.table.z) + int2(id.xy);
}

bool invocation_active(uint3 id, int2 at) {
    return all(id.xy < uint2(tiles.table.z)) && in_bounds(at);
}
