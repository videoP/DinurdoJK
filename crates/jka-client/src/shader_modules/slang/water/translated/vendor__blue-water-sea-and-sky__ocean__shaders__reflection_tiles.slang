// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/reflection_tiles.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.











static const uint REFLECTION_TILE = 16u;

[[vk::binding(0, 0)]] Texture2D<float> depth : register(t0, space0);

[[vk::binding(1, 0)]] RWStructuredBuffer<uint> tiles : register(u1, space0);


[[vk::binding(2, 0)]] RWStructuredBuffer<uint> table : register(u2, space0);

[[vk::binding(3, 0)]] ConstantBuffer<float4> reach : register(b3, space0);

groupshared Atomic<uint> marked;

uint2 tile_counts() {
    return (wp_dims(depth) + uint2(REFLECTION_TILE - 1u)) / REFLECTION_TILE;
}


[shader("compute")]
[numthreads(16, 16, 1)]
void occupancy(uint3 pixel : SV_DispatchThreadID, uint3 tile : SV_GroupID, uint index : SV_GroupIndex) {
    if (index == 0u) {
        (marked).store(0u);
    }
    GroupMemoryBarrierWithGroupSync();
    if (all(pixel.xy < wp_dims(depth)) && wp_load(depth, int2(pixel.xy), 0) > reach.x) {
        (marked).store(1u);
    }
    GroupMemoryBarrierWithGroupSync();
    if (index == 0u) {
        tiles[tile.y * tile_counts().x + tile.x] = (marked).load();
    }
}


[shader("compute")]
[numthreads(256, 1, 1)]
void sum(uint index : SV_GroupIndex) {
    let counts = tile_counts();
    for (var y = index; y < counts.y; y += 256u) {
        var run = 0u;
        for (var x = 0u; x < counts.x; x += 1u) {
            run += tiles[y * counts.x + x];
            tiles[y * counts.x + x] = run;
        }
    }
    DeviceMemoryBarrierWithGroupSync();
    let width = counts.x + 1u;
    if (index == 0u) {
        table[0] = width;
        table[1] = counts.y + 1u;
    }
    for (var x = index; x < width; x += 256u) {
        var run = 0u;
        table[2u + x] = 0u;
        for (var y = 0u; y < counts.y; y += 1u) {
            if (x > 0u) {
                run += tiles[y * counts.x + x - 1u];
            }
            table[2u + (y + 1u) * width + x] = run;
        }
    }
}


