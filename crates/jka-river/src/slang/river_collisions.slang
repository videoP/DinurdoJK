// Moving-body collisions for the sparse river pool: UE 5.8.1 WaterAdvanced
// Grid2D_SW_River PreSim (simulation stage 5) Grid2D_SW_UpdateCollisions with
// User.Collide_Meshes (NiagaraDataInterfaceRigidMeshCollisionQuery), as
// cached in river-reference/Grid2D_SW_River_Emitter.*.generated.hlsl:
//   - sample point = cell centre at Z = previous WaterHeight
//     (UseWaterHeightForCollision = true);
//   - Collide_Meshes: closest element by primitive distance (box projection,
//     GetBoxProjection), no smear, no simple path, CollisionOffset 0,
//     SDFSoftCollisionFalloff 0 -> AreaFraction 1 when Dist <= 0;
//   - inside: IsCollider = AreaFraction, CollisionVelocity = element
//     velocity (XY, grid-local) + the border pass's zero velocity.
// Upstream recomputes the grid's IsCollider/CollisionVelocity every frame
// from the border rule. Here the static bed already holds the border and void
// colliders, so only the bodies' footprints are rewritten: restore the
// previous footprints' collider values, save the new ones, stamp.
// JKA players are axis-aligned boxes (their collision hull), so only the box
// branch of the primitive query is needed. Velocity scale (the menu's
// "Deformation strength", 1 = native) multiplies the element velocity.
//
// Sparse-only deviation (documented): a dry cell with no wet 4-neighbour is
// not stamped. Upstream's dense rectangle has no residency; here a dry stamped
// cell would carry the body velocity into its state, read as non-pristine and
// grow residency after a player walking on dry land.

struct Body {
    float4 centre;
    float4 extent;
    float4 velocity;
};

struct Collisions {
    uint4 counts;
    uint4 table;
    int4 dims;
    float4 stepping;
    int4 origins[16];
    Body bodies[16];
};

[[vk::binding(0, 0)]] ConstantBuffer<Collisions> collisions : register(b0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<int> tile_slots : register(t1, space0);

uint djk_length_tile_slots() { uint n, stride; tile_slots.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] RWStructuredBuffer<float4> geometry : register(u2, space0);

uint djk_length_geometry() { uint n, stride; geometry.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] RWStructuredBuffer<float> saved : register(u3, space0);

uint djk_length_saved() { uint n, stride; saved.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] StructuredBuffer<float4> water : register(t4, space0);

uint djk_length_water() { uint n, stride; water.GetDimensions(n,stride); return n; }

bool in_bounds(int2 at) {
    return all(at >= int2(0)) && all(at < collisions.dims.xy);
}

// Storage index of a resident cell, or -1.
int cell_index(int2 at) {
    if (!in_bounds(at)) { return -1; }
    let tile = uint2(at) >> uint2(collisions.table.w);
    let slot = tile_slots[tile.y * collisions.table.x + tile.x];
    if (slot < 0) { return -1; }
    let lane = uint2(at) & uint2(collisions.table.z - 1u);
    return slot * int(collisions.table.z * collisions.table.z) + int(lane.y * collisions.table.z + lane.x);
}

uint saved_index(uint body, uint2 lane) {
    let side = collisions.counts.z;
    return (body * side + lane.y) * side + lane.x;
}

bool footprint_lane(uint3 id) {
    return all(id.xy < uint2(collisions.counts.z));
}

// The previous footprints' static collider values (bed collision velocity is
// always zero in this port: capture writes (bottom, collider, 0, 0)).
[shader("compute")]
[numthreads(8, 8, 1)]
void restore_bodies(uint3 id : SV_DispatchThreadID) {
    if (id.z >= collisions.counts.y || !footprint_lane(id)) { return; }
    let i = cell_index(collisions.origins[id.z].zw + int2(id.xy));
    let value = saved[saved_index(id.z, id.xy)];


    if (i < 0 || value < 0.0) { return; }
    let base = geometry[i];
    geometry[i] = float4(base.x, value, 0.0, 0.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void save_bodies(uint3 id : SV_DispatchThreadID) {
    if (id.z >= collisions.counts.x || !footprint_lane(id)) { return; }
    let i = cell_index(collisions.origins[id.z].xy + int2(id.xy));
    if (i < 0) {
        saved[saved_index(id.z, id.xy)] = -1.0;
        return;
    }
    saved[saved_index(id.z, id.xy)] = geometry[i].y;
}

float depth_at(int2 at) {
    let i = cell_index(at);
    if (i < 0) { return 0.0; }
    return water[i].y;
}

// GetBoxProjection_User_Collide_Meshes, distance only (an unrotated box: the
// element transform is a translation, LocalPosition = WorldPosition - centre).
float box_distance(float3 local, float3 extent) {
    let djk_half = 0.5 * extent;
    let delta = abs(local) - djk_half;
    var closest = 2;
    if (delta.x > delta.y && delta.x > delta.z) { closest = 0; } else if (delta.y > delta.z) { closest = 1; }
    let outside = length(max(delta, float3(0.0)));
    return outside + min(delta[closest], 0.0);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void stamp_bodies(uint3 id : SV_DispatchThreadID) {
    if (id.z >= collisions.counts.x || !footprint_lane(id)) { return; }
    let at = collisions.origins[id.z].xy + int2(id.xy);
    let i = cell_index(at);
    if (i < 0) { return; }
    let state = water[i];
    if (state.y <= 1e-5 && depth_at(at + int2(1, 0)) <= 1e-5 && depth_at(at - int2(1, 0)) <= 1e-5
    && depth_at(at + int2(0, 1)) <= 1e-5 && depth_at(at - int2(0, 1)) <= 1e-5) {
        return;
    }
    let dx = collisions.stepping.x;
    let position = float3((float2(at) + 0.5) * dx, state.x);

    var distance = 9999999.0;
    var velocity = float2(0.0);
    for (var b = 0u; b < collisions.counts.x; b++) {
        let body = collisions.bodies[b];
        let d = box_distance(position - body.centre.xyz, body.extent.xyz);
        if (d < distance) {
            distance = d;
            velocity = body.velocity.xy;
        }
    }

    if (distance > 0.0) { return; }
    let base = geometry[i];
    geometry[i] = float4(base.x, 1.0, velocity * collisions.stepping.y);
}
