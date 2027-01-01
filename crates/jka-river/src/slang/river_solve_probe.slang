// Infrequent steady-flow check, not a solver stage. Each workgroup summarizes
// an 8x8 block of the hydraulic state against an earlier snapshot. The CPU
// reads back two vec4 per block, asynchronously. river_solve_dense.slang and
// river_solve_pool.slang supply the state of a dense grid or of the tile pool.

// Per block: [depth change sum, velocity change sum, wet cells, depth sum],
// then [lowest and highest wet surface, unused, unused].
[[vk::binding(2, 0)]] RWStructuredBuffer<float4> block_results : register(u2, space0);

uint djk_length_block_results() { uint n, stride; block_results.GetDimensions(n,stride); return n; }

groupshared float4 sums[64];
groupshared float2 ranges[64];

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 pixel : SV_DispatchThreadID, uint local_index : SV_GroupIndex, uint3 group : SV_GroupID) {
    var sum = float4(0.0);
    var surface = float2(3.0e38, -3.0e38);
    if (probe_inside(pixel)) {
        let now = probe_state(pixel);
        let before = probe_snapshot(pixel);
        let depth = max(now.y, 0.0);
        let before_depth = max(before.y, 0.0);
        let wet = depth > 0.1 || before_depth > 0.1;
        var velocity_change = 0.0;
        if (wet) {
            velocity_change = length(now.zw - before.zw);
            surface = float2(now.x);
        }
        sum = float4(abs(depth - before_depth), velocity_change, djk_select(0.0, 1.0, wet), depth);
    }
    sums[local_index] = sum;
    ranges[local_index] = surface;
    GroupMemoryBarrierWithGroupSync();
    if (local_index == 0u) {
        var total = float4(0.0);
        var range = float2(3.0e38, -3.0e38);
        for (var i = 0u; i < 64u; i++) {
            total += sums[i];
            range = float2(min(range.x, ranges[i].x), max(range.y, ranges[i].y));
        }
        let at = probe_block(group) * 2u;
        block_results[at] = total;
        block_results[at + 1u] = float4(range, 0.0, 0.0);
    }
}
