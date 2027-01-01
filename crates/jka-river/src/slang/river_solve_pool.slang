// river_solve_probe.slang over the sparse tile pool (river_tiles.rs): one
// dispatch layer per slot.

[[vk::binding(0, 0)]] StructuredBuffer<float4> current_state : register(t0, space0);

uint djk_length_current_state() { uint n, stride; current_state.GetDimensions(n,stride); return n; }

[[vk::binding(1, 0)]] StructuredBuffer<float4> prior_state : register(t1, space0);

uint djk_length_prior_state() { uint n, stride; prior_state.GetDimensions(n,stride); return n; }

struct ProbePool {
    uint4 tile;
};

[[vk::binding(3, 0)]] ConstantBuffer<ProbePool> probe_pool : register(b3, space0);

bool probe_inside(uint3 pixel) { return all(pixel.xy < uint2(probe_pool.tile.x)); }

uint probe_cell(uint3 pixel) {
    let side = probe_pool.tile.x;
    return (pixel.z * side + pixel.y) * side + pixel.x;
}

// Height, depth and velocity.
float4 probe_state(uint3 pixel) { return current_state[probe_cell(pixel)]; }

float4 probe_snapshot(uint3 pixel) { return prior_state[probe_cell(pixel)]; }

uint probe_block(uint3 group) {
    let side = probe_pool.tile.x / 8u;
    return (group.z * side + group.y) * side + group.x;
}

