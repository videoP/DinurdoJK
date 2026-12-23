// WP04 translated source fragment: crates/jka-water/src/river/shallow_sparse.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.







struct Tiles {
    uint4 table;
    uint4 counts;
};[[vk::binding(1, 0)]] StructuredBuffer<float4> water : register(t1, space0); 
[[vk::binding(3, 0)]] RWStructuredBuffer<float4> output_water : register(u3, space0);
[[vk::binding(12, 0)]] ConstantBuffer<Tiles> tiles : register(b12, space0);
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

uint index(int2 at) { return slot_index(slot_of(at), at); }
float4 read_water(int2 at) {
    if (!in_bounds(at)) { return float4(0.0); }
    let slot = slot_of(at);
    if (slot < 0) { return float4(0.0); }
    return water[slot_index(slot, at)];
}
void write_water(int2 at, float4 value) {
    output_water[index(at)] = value;
}


float4 read_geometry(int2 at) {
    if (!in_bounds(at)) { return float4(0.0); }
    let slot = slot_of(at);
    if (slot < 0) { return float4(0.0, 1.0, 0.0, 0.0); }
    return geometry[slot_index(slot, at)];
}

int2 clamp_cell(int2 at) {
    return clamp(at, int2(0), int2(params.dimensions.xy) - 1);
}




float bilinear(float2 unit, uint channel) {
    let size = float2(params.dimensions.xy);
    let at = clamp(unit * size - 0.5, float2(0.0), size - 1.0);
    let cell = int2(floor(at));
    let f = at - float2(cell);
    let upper = clamp_cell(cell + int2(1));
    let a = read_water(cell)[channel];
    let b = read_water(int2(upper.x, cell.y))[channel];
    let c = read_water(int2(cell.x, upper.y))[channel];
    let d = read_water(upper)[channel];
    let bottom = a + f.x * (b - a);
    let top = c + f.x * (d - c);
    return bottom + f.y * (top - bottom);
}


