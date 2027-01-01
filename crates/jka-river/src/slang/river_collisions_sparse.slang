// river_collisions.slang addressing for the sparse tile pool.

[[vk::binding(1, 0)]] StructuredBuffer<int> tile_slots : register(t1, space0);

uint djk_length_tile_slots() { uint n, stride; tile_slots.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] StructuredBuffer<float4> water : register(t4, space0);

uint djk_length_water() { uint n, stride; water.GetDimensions(n,stride); return n; }

// Storage index of a resident cell, or -1.
int cell_index(int2 at) {
    if (!in_bounds(at)) { return -1; }
    let tile = uint2(at) >> uint2(collisions.table.w);
    let slot = tile_slots[tile.y * collisions.table.x + tile.x];
    if (slot < 0) { return -1; }
    let lane = uint2(at) & uint2(collisions.table.z - 1u);
    return slot * int(collisions.table.z * collisions.table.z) + int(lane.y * collisions.table.z + lane.x);
}

// Water height and depth of a stored cell.
float2 water_at(int2 at, int i) {
    return water[i].xy;
}

