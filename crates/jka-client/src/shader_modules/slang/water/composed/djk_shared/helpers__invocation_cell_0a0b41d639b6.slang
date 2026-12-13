





int2 invocation_cell(uint3 id) {
    let slot = min(id.z, max(tiles.counts.x, 1u) - 1u);
    return slot_tiles[slot] * int(tiles.table.z) + int2(id.xy);
}
