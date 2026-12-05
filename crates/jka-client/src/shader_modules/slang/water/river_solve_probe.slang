// WP04 source candidate. Reference: crates/jka-river/src/river_solve_probe.wgsl
// Preserve physical Vulkan bindings; DXIL register assignment is provisional until WGPU root-signature reflection.
// Not compiler- or runtime-validated. Original WGSL remains authoritative.
[[vk::binding(0, 0)]] Texture2DArray<float4> current_state : register(t0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> prior_state : register(t1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<float4> tile_results : register(u2, space0);

groupshared float4 contributions[64];

uint3 dims_current_state() { uint w,h,l; current_state.GetDimensions(w,h,l); return uint3(w,h,l); }

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 pixel : SV_DispatchThreadID, uint local_index : SV_GroupIndex, uint3 group : SV_GroupID) {
    let dimensions = dims_current_state().xy;
    var wave_sample = float4(0.0);
    if (all(pixel.xy < dimensions)) {
        let xy = int2(pixel.xy);
        let depth = max(current_state.Load(int4(xy, 1, 0)).x, 0.0);
        let before_depth = max(prior_state.Load(int4(xy, 1, 0)).x, 0.0);
        let wet = depth > 0.1 || before_depth > 0.1;
        var velocity_change = 0.0;
        if (wet) {
            let current_vx = current_state.Load(int4(xy, 2, 0)).x;
            let current_vy = current_state.Load(int4(xy, 3, 0)).x;
            let previous_vx = prior_state.Load(int4(xy, 2, 0)).x;
            let previous_vy = prior_state.Load(int4(xy, 3, 0)).x;
            velocity_change = length(float2(current_vx - previous_vx, current_vy - previous_vy));
        }

        wave_sample = float4(abs(depth - before_depth), velocity_change, ((wet) ? (1.0) : (0.0)), depth);
    }
    contributions[local_index] = wave_sample;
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
