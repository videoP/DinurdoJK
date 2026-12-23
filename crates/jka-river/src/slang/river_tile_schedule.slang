// Sparse river tile schedule (r_riverTileSchedule). Not an Unreal system and
// NOT local time stepping: every scheduled tile runs every native stage at the
// native dt. Mode 2 ("dormant-dry") only leaves out resident tiles on which a
// whole solver frame would be the identity, so the pool after a frame is the
// one the native all-slot dispatch writes. See LTS_DESIGN.md (Patch20).
//
// A slot is DIRTY unless every cell holds the dry fixed point in every buffer
// the stages write: both ping-pong states = (bed, 0, 0, 0), PreSim history =
// bed, PrepareSurface output = (bed, 0, 0, 0), normals = +Z and no moving-body
// collision velocity. NaN compares unequal, so it is dirty. A slot is
// scheduled when any resident tile within `halo` tiles (Chebyshev) is dirty,
// or it lies within `halo` of a forcing rectangle (source box, CFS inlet, body
// footprints): those write water into cells that still read as dry here.
// Non-resident tiles read as walls of dry water and never change, so they
// never wake a slot. Pool index = slot * tile^2 + local_y * tile + local_x.
// History (binding 4) and normals (6) come from the r_riverStorageMode
// prelude (river_storage.rs).

struct Schedule {
    uint4 counts;
    uint4 table;
    int4 seeds[40];
};

[[vk::binding(0, 0)]] ConstantBuffer<Schedule> schedule : register(b0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<float4> state_a : register(t1, space0);

uint djk_length_state_a() { uint n, stride; state_a.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] StructuredBuffer<float4> state_b : register(t2, space0);

uint djk_length_state_b() { uint n, stride; state_b.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] StructuredBuffer<float4> geometry : register(t3, space0);

uint djk_length_geometry() { uint n, stride; geometry.GetDimensions(n,stride); return n; }

[[vk::binding(5, 0)]] StructuredBuffer<float4> surface : register(t5, space0);

uint djk_length_surface() { uint n, stride; surface.GetDimensions(n,stride); return n; }

[[vk::binding(7, 0)]] RWStructuredBuffer<uint> dirty : register(u7, space0);

uint djk_length_dirty() { uint n, stride; dirty.GetDimensions(n,stride); return n; }

[[vk::binding(8, 0)]] StructuredBuffer<int> tile_slots : register(t8, space0);

uint djk_length_tile_slots() { uint n, stride; tile_slots.GetDimensions(n,stride); return n; }

[[vk::binding(9, 0)]] StructuredBuffer<int2> slot_tiles : register(t9, space0);

uint djk_length_slot_tiles() { uint n, stride; slot_tiles.GetDimensions(n,stride); return n; }

[[vk::binding(10, 0)]] RWStructuredBuffer<uint> worklist : register(u10, space0);

uint djk_length_worklist() { uint n, stride; worklist.GetDimensions(n,stride); return n; }

// Indirect dispatch arguments: tile/8, tile/8, scheduled slots.
[[vk::binding(11, 0)]] RWStructuredBuffer<uint> indirect_args : register(u11, space0);

uint djk_length_indirect_args() { uint n, stride; indirect_args.GetDimensions(n,stride); return n; }

groupshared uint group_dirty;

// dispatch (tile/8, tile/8, resident slots), after PreSim body collisions.
[shader("compute")]
[numthreads(8, 8, 1)]
void classify_tiles(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex) {
    if (lane == 0u) { group_dirty = 0u; }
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
        if (!pristine) { InterlockedOr(group_dirty, 1u); }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u && group_dirty != 0u && id.z < schedule.counts.x) {
        InterlockedOr(dirty[id.z], 1u);
    }
}

// dispatch (ceil(slots / 64), 1, 1). Worklist order is arbitrary; every cell
// reads only the source state, so it does not change any result.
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
                    awake = dirty[uint(s)] != 0u;
                }
            }
        }
    }
    if (awake) {
        uint at = (uint)0; InterlockedAdd(indirect_args[2], 1u, at);
        worklist[at] = slot;
    }
}
