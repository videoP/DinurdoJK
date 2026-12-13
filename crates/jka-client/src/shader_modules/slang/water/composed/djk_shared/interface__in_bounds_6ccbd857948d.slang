[[vk::binding(13, 0)]] StructuredBuffer<int> tile_slots : register(t13, space0); 
[[vk::binding(14, 0)]] StructuredBuffer<int2> slot_tiles : register(t14, space0);
[[vk::binding(15, 0)]] RWStructuredBuffer<Atomic<uint>> occupancy : register(u15, space0);


bool in_bounds(int2 at) {
    return all(at >= int2(0)) && all(at < int2(params.dimensions.xy));
}

int slot_of(int2 at) {
    let tile = uint2(at) >> uint2(tiles.table.w);
    return tile_slots[tile.y * tiles.table.x + tile.x];
}
uint local_index(int2 at) {
    let lane = uint2(at) & uint2(tiles.table.z - 1u);
    return lane.y * tiles.table.z + lane.x;
}
uint slot_index(int slot, int2 at) {
    return uint(slot) * tiles.table.z * tiles.table.z + local_index(at);
}
