// WP04 translated source fragment: crates/jka-water/src/river/shallow_sparse_slots.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.





int2 invocation_cell(uint3 id) {
    let slot = min(id.z, max(tiles.counts.x, 1u) - 1u);
    return slot_tiles[slot] * int(tiles.table.z) + int2(id.xy);
}
bool invocation_active(uint3 id, int2 at) {
    return id.z < tiles.counts.x && all(id.xy < uint2(tiles.table.z)) && in_bounds(at);
}



groupshared Atomic<uint> group_occupied;
[shader("compute")]
[numthreads(8, 8, 1)]
void tile_occupancy(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex) {
    if (lane == 0u) { (group_occupied).store(0u); }
    GroupMemoryBarrierWithGroupSync();
    let at = invocation_cell(id);
    if (invocation_active(id, at)) {
        let i = index(at);
        if (any(water[i] != float4(geometry[i].x, 0.0, 0.0, 0.0))) {
            (group_occupied).or(1u);
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u && (group_occupied).load() != 0u && id.z < tiles.counts.x) {
        (occupancy[id.z]).or(1u);
    }
}


