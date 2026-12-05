// WP04 translated source fragment: crates/jka-water/src/river/shallow_sparse_worklist.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.





[[vk::binding(0, 1)]] StructuredBuffer<uint> worklist : register(t0, space1);

int2 invocation_cell(uint3 id) {
    return slot_tiles[worklist[id.z]] * int(tiles.table.z) + int2(id.xy);
}
bool invocation_active(uint3 id, int2 at) {
    return all(id.xy < uint2(tiles.table.z)) && in_bounds(at);
}


