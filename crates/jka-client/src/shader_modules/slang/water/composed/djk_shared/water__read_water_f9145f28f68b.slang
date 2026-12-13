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
