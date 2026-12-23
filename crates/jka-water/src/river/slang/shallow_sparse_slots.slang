// Native sparse invocation (A): one workgroup layer per resident slot.
// Appended to shallow.wgsl + shallow_sparse.wgsl. The worklist variant
// (shallow_sparse_worklist.wgsl) replaces only these two functions.

// One workgroup layer per resident slot: dispatch (tile/8, tile/8, slots).
int2 invocation_cell(uint3 id) {
    let slot = min(id.z, max(tiles.counts.x, 1u) - 1u);
    return slot_tiles[slot] * int(tiles.table.z) + int2(id.xy);
}

bool invocation_active(uint3 id, int2 at) {
    return id.z < tiles.counts.x && all(id.xy < uint2(tiles.table.z)) && in_bounds(at);
}

// Per-slot occupancy after a frame: any cell that is not dry, still water at
// its bed. The host keeps a guard ring of resident tiles around these.
groupshared uint group_occupied;

[shader("compute")]
[numthreads(8, 8, 1)]
void tile_occupancy(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex) {
    if (lane == 0u) { group_occupied = 0u; }
    GroupMemoryBarrierWithGroupSync();
    let at = invocation_cell(id);
    if (invocation_active(id, at)) {
        let i = index(at);
        if (any(water[i] != float4(geometry[i].x, 0.0, 0.0, 0.0))) {
            InterlockedOr(group_occupied, 1u);
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u && group_occupied != 0u && id.z < tiles.counts.x) {
        InterlockedOr(occupancy[id.z], 1u);
    }
}
