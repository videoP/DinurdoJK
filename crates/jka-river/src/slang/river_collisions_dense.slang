// river_collisions.slang addressing for one dense rectangle (river_gpu.rs).

[[vk::binding(4, 0)]] Texture2DArray<float4> water : register(t4, space0);

// Storage index of a cell, or -1.
int cell_index(int2 at) {
    if (!in_bounds(at)) { return -1; }
    return at.y * collisions.dims.x + at.x;
}

// Water height and depth of a stored cell.
float2 water_at(int2 at, int i) {
    return float2(textureLoad(water, at, 0, 0).x, textureLoad(water, at, 1, 0).x);
}

