[shader("compute")]
[numthreads(8, 8, 1)]
void tile_occupancy(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex) {
    if (lane == 0u) { (group_occupied).store(0u); }
    GroupMemoryBarrierWithGroupSync();
    let at = invocation_cell(id);
    if (invocation_active(id, at)) {
        let i = index(at);
        if (any(water[i] != float4(geometry[i].x, 0.0, 0.0, 0.0))) {
            (group_occupied).or(1u);
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u && (group_occupied).load() != 0u && id.z < tiles.counts.x) {
        (occupancy[id.z]).or(1u);
    }
}
