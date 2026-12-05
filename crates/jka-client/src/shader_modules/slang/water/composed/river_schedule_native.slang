// WP04 source candidate, offline assembled before translation.
// Storage-specific prelude from river_storage.rs
#include "../translated/wp04_compat.slang"

[[vk::binding(4, 0)]] StructuredBuffer<float> history : register(t4, space0);
[[vk::binding(6, 0)]] StructuredBuffer<float4> normals : register(t6, space0);
bool history_rests(uint i, float bed) { return history[i] == bed; }
bool normal_rests(uint i) { return all(normals[i] == float4(0.0, 0.0, 1.0, 0.0)); }



















struct Schedule {
    uint4 counts;
    uint4 table;
    int4 seeds[40];
};[[vk::binding(0, 0)]] ConstantBuffer<Schedule> schedule : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<float4> state_a : register(t1, space0);
[[vk::binding(2, 0)]] StructuredBuffer<float4> state_b : register(t2, space0);
[[vk::binding(3, 0)]] StructuredBuffer<float4> geometry : register(t3, space0);
[[vk::binding(5, 0)]] StructuredBuffer<float4> surface : register(t5, space0);
[[vk::binding(7, 0)]] RWStructuredBuffer<Atomic<uint>> dirty : register(u7, space0);
[[vk::binding(8, 0)]] StructuredBuffer<int> tile_slots : register(t8, space0); 
[[vk::binding(9, 0)]] StructuredBuffer<int2> slot_tiles : register(t9, space0);
[[vk::binding(10, 0)]] RWStructuredBuffer<uint> worklist : register(u10, space0);

[[vk::binding(11, 0)]] RWStructuredBuffer<Atomic<uint>> indirect_args : register(u11, space0);

groupshared Atomic<uint> group_dirty;


[shader("compute")]
[numthreads(8, 8, 1)]
void classify_tiles(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex) {
    if (lane == 0u) { (group_dirty).store(0u); }
    GroupMemoryBarrierWithGroupSync();
    let tile = schedule.counts.y;
    if (id.z < schedule.counts.x && all(id.xy < uint2(tile))) {
        let i = id.z * tile * tile + id.y * tile + id.x;
        let geo = geometry[i];
        let rest = float4(geo.x, 0.0, 0.0, 0.0);
        let pristine = all(state_a[i] == rest) && all(state_b[i] == rest)
            && history_rests(i, geo.x) && all(surface[i] == rest)
            && normal_rests(i)
            && all(geo.zw == float2(0.0));
        if (!pristine) { (group_dirty).or(1u); }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u && (group_dirty).load() != 0u && id.z < schedule.counts.x) {
        (dirty[id.z]).or(1u);
    }
}



[shader("compute")]
[numthreads(64, 1, 1)]
void build_worklist(uint3 id : SV_DispatchThreadID) {
    let slot = id.x;
    if (slot >= schedule.counts.x) { return; }
    let t = slot_tiles[slot];
    let halo = int(schedule.counts.z);
    var awake = schedule.table.z == 0u;
    for (var k = 0u; k < schedule.counts.w && !awake; k++) {
        let r = schedule.seeds[k];
        awake = all(t >= r.xy - int2(halo)) && all(t <= r.zw + int2(halo));
    }
    let size = int2(schedule.table.xy);
    for (var y = -halo; y <= halo && !awake; y++) {
        for (var x = -halo; x <= halo && !awake; x++) {
            let n = t + int2(x, y);
            if (all(n >= int2(0)) && all(n < size)) {
                let s = tile_slots[uint(n.y) * schedule.table.x + uint(n.x)];
                if (s >= 0) {
                    awake = (dirty[uint(s)]).load() != 0u;
                }
            }
        }
    }
    if (awake) {
        worklist[(indirect_args[2]).add(1u)] = slot;
    }
}


