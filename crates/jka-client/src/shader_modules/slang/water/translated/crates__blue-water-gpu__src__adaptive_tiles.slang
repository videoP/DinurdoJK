// WP04 translated source fragment: crates/blue-water-gpu/src/adaptive_tiles.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.








[[vk::binding(0, 0)]] Texture2D<float4> reduced_color : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float> reduced_depth : register(t1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<uint> tiles : register(u2, space0);

[[vk::binding(3, 0)]] ConstantBuffer<float4> params : register(b3, space0);

static const uint DENSE_BLOCKS = 8u;

groupshared Atomic<uint> reasons[5];


groupshared float3 neighbourhood[100];



uint block_reason(uint centre) {
    var lum: float[9] = (float[9])0;
    var depth: float[9] = (float[9])0;
    for (var j = 0u; j < 3u; j++) {
        for (var i = 0u; i < 3u; i++) {
            let value = neighbourhood[centre - 11u + j * 10u + i];
            if (value.z < 0.5) { return 1u; }
            if (params.y > 0.5 && value.z > 1.5) { return 4u; }
            lum[j * 3u + i] = value.x;
            depth[j * 3u + i] = value.y;
        }
    }
    
    for (var n = 0; n < 9; n++) {
        if (abs(depth[n] - depth[4]) * 600.0 > 0.5) { return 2u; }
    }
    let pairs = wp_array_60b773f4d0(int2(3, 5), int2(1, 7), int2(0, 8), int2(2, 6));
    for (var k = 0; k < 4; k++) {
        let a = pairs[k].x;
        let b = pairs[k].y;
        let level = lum[a] + lum[b] + 2.0 * lum[4];
        if (abs(lum[a] + lum[b] - 2.0 * lum[4]) > params.x * level + 1e-6) { return 3u; }
    }
    return 0u;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void classify(uint3 id : SV_DispatchThreadID, uint local : SV_GroupIndex, uint3 group : SV_GroupID, uint3 groups : WP_UNMAPPED_NumWorkgroups) {
    if (local < 5u) {
        (reasons[local]).store(0u);
    }
    let dim = int2(wp_dims(reduced_color));
    let tile_origin = int2(group.xy * 8u) - 1;
    for (var i = local; i < 100u; i += 64u) {
        let offset = int2(int(i % 10u), int(i / 10u));
        let at = clamp(tile_origin + offset, int2(0), dim - 1);
        let shaded = wp_load(reduced_color, at, 0);
        let depth = wp_load(reduced_depth, at, 0);
        neighbourhood[i] = float3(dot(shaded.rgb, float3(0.2126, 0.7152, 0.0722)), depth, shaded.a);
    }
    GroupMemoryBarrierWithGroupSync();
    let centre = 11u + (local / 8u) * 10u + local % 8u;
    
    if (all(int2(id.xy) < dim) && neighbourhood[centre].z >= 0.5) {
        (reasons[block_reason(centre)]).add(1u);
    }
    GroupMemoryBarrierWithGroupSync();
    if (local == 0u) {
        var reason = 0u;
        if ((reasons[3]).load() >= DENSE_BLOCKS) { reason = 3u; }
        if ((reasons[2]).load() > 0u) { reason = 2u; }
        if ((reasons[1]).load() > 0u) { reason = 1u; }
        if (params.y > 0.5 && ((reasons[4]).load() > 0u
            || (reasons[0]).load() + (reasons[1]).load() + (reasons[2]).load() + (reasons[3]).load() == 0u)) {
            reason = 4u;
        }
        tiles[group.y * groups.x + group.x] = reason;
    }
}

func wp_array_60b773f4d0(a0: int2, a1: int2, a2: int2, a3: int2) -> int2[4] { var a: int2[4] = {a0, a1, a2, a3}; return a; }
