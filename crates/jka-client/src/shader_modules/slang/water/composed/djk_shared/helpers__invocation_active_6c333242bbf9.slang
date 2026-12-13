bool invocation_active(uint3 id, int2 at) {
    return id.z < tiles.counts.x && all(id.xy < uint2(tiles.table.z)) && in_bounds(at);
}
