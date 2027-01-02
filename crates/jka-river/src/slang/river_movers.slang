// Moving brush models in a promoted river (r_riverMovers; not an Unreal stage). For every cell: how much of the
// water column a mover's brushes fill, and how fast they move there. shallow.slang's source_and_sink drags the
// water along with it. Results lie in fields a promoted river leaves free: geometry.zw (collider velocity, read
// only where geometry.y > 0) and water_info.w.
struct Mover {
    int4 rect;       // first cell, size
    int4 clear;      // the cells of its last stamp
    uint4 brushes;   // first vector in `planes`, brushes
    float4 origin;   // of the mover from the grid corner, and from the river's zero height; map units
    float4 axis[3];  // forward, left, up
    float4 speed;    // of the origin; map units/s
    float4 turn[3];  // of the axes, per second
};

struct Movers {
    uint4 counts;    // movers, clears, grid size
    float4 scale;    // cell in map units, cm per map unit
    Mover movers[8];
};

[[vk::binding(0, 0)]] ConstantBuffer<Movers> movers : register(b0, space0);
// Per brush: its number of planes, then the planes (inside: dot(xyz, p) <= w), in model space.
[[vk::binding(1, 0)]] StructuredBuffer<float4> planes : register(t1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<float4> geometry : register(u2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<float4> water_info : register(u3, space0);
[[vk::binding(4, 0)]] Texture2DArray<float4> water : register(t4, space0);

int cell_index(int4 rect, uint2 lane) {
    let at = rect.xy + int2(lane);
    if (any(int2(lane) >= rect.zw) || any(at < int2(0)) || any(at >= int2(movers.counts.zw))) { return -1; }
    return at.y * int(movers.counts.z) + at.x;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void clear_movers(uint3 id : SV_DispatchThreadID) {
    if (id.z >= movers.counts.y) { return; }
    let i = cell_index(movers.movers[id.z].clear, id.xy);
    if (i < 0) { return; }
    let base = geometry[i];
    // A player standing here keeps the velocity of its own stamp.
    if (base.y <= 0.0) { geometry[i] = float4(base.xy, 0.0, 0.0); }
    let info = water_info[i];
    water_info[i] = float4(info.xyz, 0.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void stamp_movers(uint3 id : SV_DispatchThreadID) {
    if (id.z >= movers.counts.x) { return; }
    let mover = movers.movers[id.z];
    let i = cell_index(mover.rect, id.xy);
    if (i < 0) { return; }
    let base = geometry[i];
    let at = mover.rect.xy + int2(id.xy);
    let depth = textureLoad(water, at, 1, 0).x / movers.scale.y;
    if (base.y > 0.0 || depth <= 1e-3) { return; }

    // The water column as a ray from the bed up, in model space.
    let foot = float3((float2(at) + 0.5) * movers.scale.x, base.x / movers.scale.y) - mover.origin.xyz;
    let from = float3(dot(foot, mover.axis[0].xyz), dot(foot, mover.axis[1].xyz), dot(foot, mover.axis[2].xyz));
    let up = float3(mover.axis[0].z, mover.axis[1].z, mover.axis[2].z);
    var filled = 0.0;
    var velocity = float2(0.0);
    var next = mover.brushes.x;
    for (var b = 0u; b < mover.brushes.y; b++) {
        let count = uint(planes[next].x);
        var low = 0.0;
        var high = depth;
        for (var k = 1u; k <= count; k++) {
            let plane = planes[next + k];
            let rest = plane.w - dot(plane.xyz, from);
            let slope = dot(plane.xyz, up);
            if (abs(slope) < 1e-5) { if (rest < 0.0) { high = -1.0; } }
            else if (slope > 0.0) { high = min(high, rest / slope); }
            else { low = max(low, rest / slope); }
        }
        next += count + 1u;
        if (high <= low) { continue; }
        let p = from + up * (0.5 * (low + high));
        let v = mover.speed.xyz + mover.turn[0].xyz * p.x + mover.turn[1].xyz * p.y + mover.turn[2].xyz * p.z;
        filled += high - low;
        velocity += v.xy * (high - low);
    }
    if (filled <= 0.0) { return; }
    geometry[i] = float4(base.xy, velocity / filled * movers.scale.y);
    let info = water_info[i];
    water_info[i] = float4(info.xyz, min(filled / depth, 1.0));
}
