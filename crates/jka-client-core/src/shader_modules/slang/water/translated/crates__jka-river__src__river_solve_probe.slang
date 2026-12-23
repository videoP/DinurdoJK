// WP04 translated source fragment: crates/jka-river/src/river_solve_probe.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



[[vk::binding(0, 0)]] Texture2DArray<float4> current_state : register(t0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> prior_state : register(t1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<float4> tile_results : register(u2, space0);

groupshared float4 contributions[64];

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 pixel : SV_DispatchThreadID, uint local_index : SV_GroupIndex, uint3 group : SV_GroupID) {
    let dimensions = wp_dims(current_state);
    var wp_sample_value = float4(0.0);
    if (all(pixel.xy < dimensions)) {
        let xy = int2(pixel.xy);
        let depth = max(wp_load(current_state, xy, 1, 0).x, 0.0);
        let before_depth = max(wp_load(prior_state, xy, 1, 0).x, 0.0);
        let wet = depth > 0.1 || before_depth > 0.1;
        var velocity_change = 0.0;
        if (wet) {
            let current_vx = wp_load(current_state, xy, 2, 0).x;
            let current_vy = wp_load(current_state, xy, 3, 0).x;
            let previous_vx = wp_load(prior_state, xy, 2, 0).x;
            let previous_vy = wp_load(prior_state, xy, 3, 0).x;
            velocity_change = length(float2(current_vx - previous_vx, current_vy - previous_vy));
        }
        
        wp_sample_value = float4(abs(depth - before_depth), velocity_change, select(wet, 1.0, 0.0), depth);
    }
    contributions[local_index] = wp_sample_value;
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


