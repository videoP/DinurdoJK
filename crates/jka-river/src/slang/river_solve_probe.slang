// Infrequent steady-flow check, not a solver stage. Each workgroup summarizes
// an 8x8 tile of the actual hydraulic state against its preceding snapshot.
// The CPU reads back only one vec4 per tile, asynchronously.

[[vk::binding(0, 0)]] Texture2DArray<float4> current_state : register(t0, space0);

[[vk::binding(1, 0)]] Texture2DArray<float4> prior_state : register(t1, space0);

[[vk::binding(2, 0)]] RWStructuredBuffer<float4> tile_results : register(u2, space0);

uint djk_length_tile_results() { uint n, stride; tile_results.GetDimensions(n,stride); return n; }

groupshared float4 contributions[64];

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 pixel : SV_DispatchThreadID, uint local_index : SV_GroupIndex, uint3 group : SV_GroupID) {
    let dimensions = textureDimensions(current_state);
    var djk_sample = float4(0.0);
    if (all(pixel.xy < dimensions)) {
        let xy = int2(pixel.xy);
        let depth = max(textureLoad(current_state, xy, 1, 0).x, 0.0);
        let before_depth = max(textureLoad(prior_state, xy, 1, 0).x, 0.0);
        let wet = depth > 0.1 || before_depth > 0.1;
        var velocity_change = 0.0;
        if (wet) {
            let current_vx = textureLoad(current_state, xy, 2, 0).x;
            let current_vy = textureLoad(current_state, xy, 3, 0).x;
            let previous_vx = textureLoad(prior_state, xy, 2, 0).x;
            let previous_vy = textureLoad(prior_state, xy, 3, 0).x;
            velocity_change = length(float2(current_vx - previous_vx, current_vy - previous_vy));
        }

        djk_sample = float4(abs(depth - before_depth), velocity_change, djk_select(0.0, 1.0, wet), depth);
    }
    contributions[local_index] = djk_sample;
    GroupMemoryBarrierWithGroupSync();
    if (local_index == 0u) {
        var result = float4(0.0);
        for (var i = 0u; i < 64u; i++) {
            result += contributions[i];
        }
        let groups_wide = (dimensions.x + 7u) / 8u;
        tile_results[group.y * groups_wide + group.x] = result;
    }
}
