// WP02 standalone source candidate; derived from live WGSL and composed helpers.
// See RESULTS.md for origin, ABI and unverified backend status.
struct Particle {
    float3 position;
    float inv_mass;
    float3 velocity;
    int phase;
    float3 prev_position;
    float pad;
};
struct Constraint {
    uint a;
    uint b;
    float rest_length;
    float compliance;
    float break_force;
    float damping;
};
struct Delta {
    int x;
    int y;
    int z;
    int count;
};

struct Collider {
    float4 a;
    float4 b;
    float4 x;
    float4 y;
    float4 z;
};
struct Params {
    uint particle_count;
    uint constraint_count;
    uint table_size;
    uint sphere_count;
    uint capsule_count;
    uint box_count;
    float dt;
    float sor;
    float3 gravity;
    float damping;
    float cell_size;
    float radius;
    float friction_static;
    float friction_kinetic;
    float max_depenetration_speed;
    float ground_z;
    uint rigid_count;
    float pad1;
};
struct Transfer {
    float4 new_x;
    float4 new_y;
    float4 new_z;
    float4 new_origin;
    float4 inv_x;
    float4 inv_y;
    float4 inv_z;
    uint offset;
    uint count;
    int phase;
    uint reset;
};
[[vk::binding(0, 0)]] RWStructuredBuffer<Particle> particles : register(u0, space0);
[[vk::binding(1, 0)]] RWStructuredBuffer<Constraint> constraints : register(u1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<Delta> deltas : register(u2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<int> hash_head : register(u3, space0);
[[vk::binding(4, 0)]] RWStructuredBuffer<int> hash_next : register(u4, space0);
[[vk::binding(5, 0)]] RWStructuredBuffer<Collider> colliders : register(u5, space0);
[[vk::binding(6, 0)]] RWStructuredBuffer<float4> render_previous : register(u6, space0);
[[vk::binding(7, 0)]] RWStructuredBuffer<float4> local_positions : register(u7, space0);
[[vk::binding(9, 0)]] RWStructuredBuffer<float4> local_previous : register(u9, space0);
[[vk::binding(10, 0)]] RWStructuredBuffer<float4> local_targets : register(u10, space0);

[[vk::binding(11, 0)]] RWStructuredBuffer<Particle> instance_particles : register(u11, space0);
[[vk::binding(12, 0)]] RWStructuredBuffer<float4> instance_previous : register(u12, space0);

struct RigidBody {
    uint particle_offset;
    uint particle_count;
    uint pad0;
    uint pad1;
    float4 quaternion;
    float3 xcm;
    float pad2;
};
[[vk::binding(13, 0)]] RWStructuredBuffer<RigidBody> rigid_bodies : register(u13, space0);
[[vk::binding(14, 0)]] RWStructuredBuffer<uint> rigid_particle_indices : register(u14, space0);
[[vk::binding(15, 0)]] RWStructuredBuffer<float4> rigid_rest_offsets : register(u15, space0);
[[vk::binding(0, 1)]] ConstantBuffer<Params> params : register(b0, space1);
[[vk::binding(0, 2)]] ConstantBuffer<Transfer> transfer : register(b0, space2);
static const float FP_SCALE = 100000.0;
static const float FP_INV = 1.0 / FP_SCALE;

[shader("compute")]
[numthreads(256, 1, 1)]
void predict(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.particle_count) { return; }
    var p = particles[id.x];
    if (p.inv_mass == 0.0) { return; }
    p.prev_position = p.position;
    p.velocity += params.dt * params.gravity;
    p.position += params.dt * p.velocity;
    particles[id.x] = p;
}

[shader("compute")]
[numthreads(256, 1, 1)]
void clear_deltas(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.particle_count) { return; }
    int ignored;
    InterlockedExchange(deltas[id.x].x, 0, ignored);
    InterlockedExchange(deltas[id.x].y, 0, ignored);
    InterlockedExchange(deltas[id.x].z, 0, ignored);
    InterlockedExchange(deltas[id.x].count, 0, ignored);
}

float round_even(float x) {
    let lo = floor(x);
    let frac = x - lo;
    if (frac == 0.5) { return select((int(lo) & 1) != 0, lo + 1.0, lo); }
    return select(frac > 0.5, lo + 1.0, lo);
}

void accumulate(uint i, float3 d) {
    InterlockedAdd(deltas[i].x, int(round_even(d.x * FP_SCALE)));
    InterlockedAdd(deltas[i].y, int(round_even(d.y * FP_SCALE)));
    InterlockedAdd(deltas[i].z, int(round_even(d.z * FP_SCALE)));
    InterlockedAdd(deltas[i].count, 1);
}

[shader("compute")]
[numthreads(256, 1, 1)]
void solve_distance(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.constraint_count) { return; }
    let c = constraints[id.x];
    if (c.rest_length < 0.0) { return; }
    let pa = particles[c.a];
    let pb = particles[c.b];
    let w_sum = pa.inv_mass + pb.inv_mass;
    if (w_sum == 0.0) { return; }
    let diff = pb.position - pa.position;
    let dist = length(diff);
    if (dist < 1e-7) { return; }
    let n = diff / dist;
    let alpha_tilde = c.compliance / (params.dt * params.dt);
    let gamma = (c.compliance * c.damping) / params.dt;
    let constraint = dist - c.rest_length;
    let damping_term = gamma * dot(n, (pb.position - pb.prev_position) - (pa.position - pa.prev_position));
    let dlambda = (-constraint - damping_term) / ((1.0 + gamma) * w_sum + alpha_tilde);
    if (c.break_force > 0.0) {
        let force = abs(dlambda) / params.dt;
        if (force > c.break_force) {
            constraints[id.x].rest_length = -1.0;
            return;
        }
    }
    accumulate(c.a, -pa.inv_mass * dlambda * n);
    accumulate(c.b, pb.inv_mass * dlambda * n);
}

[shader("compute")]
[numthreads(256, 1, 1)]
void apply_deltas(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.particle_count) { return; }
    var p = particles[id.x];
    if (p.inv_mass == 0.0) { return; }
    int count; InterlockedAdd(deltas[id.x].count, 0, count);
    if (count == 0) { return; }
    int dx; int dy; int dz;
    InterlockedAdd(deltas[id.x].x, 0, dx); InterlockedAdd(deltas[id.x].y, 0, dy); InterlockedAdd(deltas[id.x].z, 0, dz);
    let delta = float3(float(dx), float(dy), float(dz)) * FP_INV;
    p.position += params.sor * delta / float(count);
    particles[id.x] = p;
}

int3 world_to_cell(float3 pos) {
    return int3(floor(pos / params.cell_size));
}

uint cell_hash(int3 cell) {

    let h = (asuint(cell.x) * 92837111u) ^ (asuint(cell.y) * 689287499u) ^ (asuint(cell.z) * 283923481u);
    return h % params.table_size;
}

[shader("compute")]
[numthreads(256, 1, 1)]
void clear_hash(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.table_size) { return; }
    int ignored;
    InterlockedExchange(hash_head[id.x], -1, ignored);
}

// slangc 2026.8 access-violates when an InterlockedExchange result on a buffer
// element is stored. Emit the atomic directly (Device scope, relaxed, as the
// WGSL atomicExchange). Do not restore the intrinsic without testing that: the
// in-process compiler would take the game down instead of falling back.
int djk_atomic_swap(__ref int slot, int value) {
    __target_switch {
    case spirv: return spirv_asm { result:$$int = OpAtomicExchange &slot Device None $value; };
    default: { int old; InterlockedExchange(slot, value, old); return old; }
    }
}

[shader("compute")]
[numthreads(256, 1, 1)]
void build_hash(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.particle_count) { return; }
    let hash = cell_hash(world_to_cell(particles[id.x].position));
    hash_next[id.x] = djk_atomic_swap(hash_head[hash], int(id.x));
}

[shader("compute")]
[numthreads(256, 1, 1)]
void solve_contact(uint3 id : SV_DispatchThreadID) {
    let i = id.x;
    if (i >= params.particle_count) { return; }
    let pi = particles[i];
    if (pi.inv_mass == 0.0) { return; }
    let cell_i = world_to_cell(pi.position);
    for (var dx = -1; dx <= 1; dx++) {
        for (var dy = -1; dy <= 1; dy++) {
            for (var dz = -1; dz <= 1; dz++) {
                let hash = cell_hash(cell_i + int3(dx, dy, dz));
                int j; InterlockedAdd(hash_head[hash], 0, j);
                while (j >= 0) {
                    let ju = uint(j);
                    if (ju != i) {
                        let pj = particles[ju];
                        if (pi.phase != 0 && pi.phase == pj.phase) {
                            j = hash_next[ju];
                            continue;
                        }
                        let delta = pi.position - pj.position;
                        let dist2 = dot(delta, delta);
                        let min_d = params.radius + params.radius;
                        if (dist2 < min_d * min_d && dist2 > 1e-10) {
                            let dist = sqrt(dist2);
                            let n = delta / dist;
                            var penetration = min_d - dist;
                            let max_corr = params.max_depenetration_speed * params.dt;
                            penetration = min(penetration, max_corr);
                            let w_sum = pi.inv_mass + pj.inv_mass;
                            if (w_sum > 0.0) {
                                let s = penetration / w_sum;
                                accumulate(i, n * (s * pi.inv_mass));
                                accumulate(ju, -n * (s * pj.inv_mass));
                                let dx_rel = (pi.position - pi.prev_position) - (pj.position - pj.prev_position);
                                let dxt = dx_rel - dot(dx_rel, n) * n;
                                let len = length(dxt);
                                if (len > 1e-7) {
                                    let limit = select(len < params.friction_static * penetration, len, params.friction_kinetic * penetration);
                                    let scale = min(len, limit);
                                    let t_dir = dxt / len;
                                    accumulate(i, -t_dir * scale * (pi.inv_mass / w_sum));
                                    accumulate(ju, t_dir * scale * (pj.inv_mass / w_sum));
                                }
                            }
                        }
                    }
                    j = hash_next[ju];
                }
            }
        }
    }
}

[shader("compute")]
[numthreads(256, 1, 1)]
void solve_ground(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.particle_count) { return; }
    var p = particles[id.x];
    if (p.inv_mass == 0.0) { return; }
    let min_z = params.ground_z + params.radius;
    if (p.position.z < min_z) {
        let penetration = min_z - p.position.z;
        p.position.z = min_z;
        let dx = p.position - p.prev_position;
        let dxt = dx.xy;
        let len = length(dxt);
        if (len > 1e-7) {
            let limit = select(len < params.friction_static * penetration, len, params.friction_kinetic * penetration);
            let correction = dxt / len * min(len, limit);
            p.position.x -= correction.x;
            p.position.y -= correction.y;
        }
    }
    particles[id.x] = p;
}

Particle primitive_contact(Particle p_in, float3 closest, float3 n, float min_dist, float penetration) {
    var p = p_in;
    let dx = p.position - p.prev_position;
    p.position = closest + n * min_dist;
    let prev_diff = p.prev_position - closest;
    let prev_proj = dot(prev_diff, n);
    if (prev_proj < min_dist) { p.prev_position += (min_dist - prev_proj) * n; }
    let dx_t = dx - dot(dx, n) * n;
    let len = length(dx_t);
    if (len > 1e-7) {
        let limit = select(len < params.friction_static * penetration, len, params.friction_kinetic * penetration);
        p.position -= (dx_t / len) * min(len, limit);
    }
    return p;
}

[shader("compute")]
[numthreads(256, 1, 1)]
void solve_sphere(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.particle_count) { return; }
    var p = particles[id.x];
    if (p.inv_mass == 0.0) { return; }
    for (var i = 0u; i < params.sphere_count; i++) {
        let sc = colliders[i];
        let diff = p.position - sc.a.xyz;
        let dist = length(diff);
        let min_dist = sc.a.w + params.radius;
        if (dist < min_dist && dist > 1e-7) {
            p = primitive_contact(p, sc.a.xyz, diff / dist, min_dist, min_dist - dist);
        }
    }
    particles[id.x] = p;
}

[shader("compute")]
[numthreads(256, 1, 1)]
void solve_capsule(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.particle_count) { return; }
    var p = particles[id.x];
    if (p.inv_mass == 0.0) { return; }
    for (var i = 0u; i < params.capsule_count; i++) {
        let cc = colliders[params.sphere_count + i];
        let ab = cc.b.xyz - cc.a.xyz;
        let ab_len2 = dot(ab, ab);
        var closest = cc.a.xyz;
        if (ab_len2 >= 1e-10) {
            let t = clamp(dot(p.position - cc.a.xyz, ab) / ab_len2, 0.0, 1.0);
            closest += t * ab;
        }
        let diff = p.position - closest;
        let dist = length(diff);
        let min_dist = cc.a.w + params.radius;
        if (dist < min_dist && dist > 1e-7) {
            p = primitive_contact(p, closest, diff / dist, min_dist, min_dist - dist);
        }
    }
    particles[id.x] = p;
}

[shader("compute")]
[numthreads(256, 1, 1)]
void solve_box(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.particle_count) { return; }
    var p = particles[id.x];
    if (p.inv_mass == 0.0) { return; }
    for (var i = 0u; i < params.box_count; i++) {
        let bc = colliders[params.sphere_count + params.capsule_count + i];
        let rel = p.position - bc.a.xyz;
        let local = float3(dot(rel, bc.x.xyz), dot(rel, bc.y.xyz), dot(rel, bc.z.xyz));
        let clamped = clamp(local, -bc.b.xyz, bc.b.xyz);
        let diff_local = local - clamped;
        let dist = length(diff_local);
        float3 n;
        float3 closest;
        float penetration;
        if (dist > 1e-7) {
            if (dist >= params.radius) { continue; }
            let n_local = diff_local / dist;
            n = n_local.x * bc.x.xyz + n_local.y * bc.y.xyz + n_local.z * bc.z.xyz;
            closest = bc.a.xyz + clamped.x * bc.x.xyz + clamped.y * bc.y.xyz + clamped.z * bc.z.xyz;
            penetration = params.radius - dist;
        } else {
            let dist_to_face = bc.b.xyz - abs(local);
            float3 n_local;
            if (dist_to_face.x <= dist_to_face.y && dist_to_face.x <= dist_to_face.z) {
                n_local = float3(select(local.x >= 0.0, 1.0, -1.0), 0.0, 0.0);
            } else if (dist_to_face.y <= dist_to_face.z) {
                n_local = float3(0.0, select(local.y >= 0.0, 1.0, -1.0), 0.0);
            } else {
                n_local = float3(0.0, 0.0, select(local.z >= 0.0, 1.0, -1.0));
            }
            let min_face_dist = min(dist_to_face.x, min(dist_to_face.y, dist_to_face.z));
            n = n_local.x * bc.x.xyz + n_local.y * bc.y.xyz + n_local.z * bc.z.xyz;
            penetration = params.radius + min_face_dist;
            let face_local = local + n_local * min_face_dist;
            closest = bc.a.xyz + face_local.x * bc.x.xyz + face_local.y * bc.y.xyz + face_local.z * bc.z.xyz;
        }
        p = primitive_contact(p, closest, n, params.radius, penetration);
    }
    particles[id.x] = p;
}

[shader("compute")]
[numthreads(256, 1, 1)]
void update_velocity(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.particle_count) { return; }
    var p = particles[id.x];
    if (p.inv_mass == 0.0) { return; }
    p.velocity = (p.position - p.prev_position) / params.dt;
    p.velocity *= max(0.0, 1.0 - params.damping * params.dt);
    particles[id.x] = p;
}

float3x3 quat_to_matrix(float4 q) {
    let xx = q.x*q.x; let yy = q.y*q.y; let zz = q.z*q.z;
    let xy = q.x*q.y; let xz = q.x*q.z; let yz = q.y*q.z;
    let wx = q.w*q.x; let wy = q.w*q.y; let wz = q.w*q.z;
    
    return float3x3(
        float3(1.0-2.0*(yy+zz), 2.0*(xy+wz), 2.0*(xz-wy)),
        float3(2.0*(xy-wz), 1.0-2.0*(xx+zz), 2.0*(yz+wx)),
        float3(2.0*(xz+wy), 2.0*(yz-wx), 1.0-2.0*(xx+yy)));
}

float4 quat_mul(float4 a, float4 b) {
    return float4(
        a.w*b.x + a.x*b.w + a.y*b.z - a.z*b.y,
        a.w*b.y - a.x*b.z + a.y*b.w + a.z*b.x,
        a.w*b.z + a.x*b.y - a.y*b.x + a.z*b.w,
        a.w*b.w - a.x*b.x - a.y*b.y - a.z*b.z);
}

[shader("compute")]
[numthreads(64, 1, 1)]
void solve_rigid_body(uint3 id : SV_DispatchThreadID) {
    let rigid_id = id.x;
    if (rigid_id >= params.rigid_count) { return; }
    let rb = rigid_bodies[rigid_id];
    let n = rb.particle_count;
    let base_idx = rb.particle_offset;
    var xcm = float3(0.0);
    var total_mass = 0.0;
    for (var i = 0u; i < n; i++) {
        let p = particles[rigid_particle_indices[base_idx+i]];
        var m = 0.0;
        if (p.inv_mass > 0.0) { m = 1.0 / p.inv_mass; }
        xcm += m*p.position;
        total_mass += m;
    }
    if (total_mass < 1e-9) { return; }
    xcm /= total_mass;
    var ac0 = float3(0.0);
    var ac1 = float3(0.0);
    var ac2 = float3(0.0);
    for (var i = 0u; i < n; i++) {
        let p = particles[rigid_particle_indices[base_idx+i]];
        var m = 0.0;
        if (p.inv_mass > 0.0) { m = 1.0 / p.inv_mass; }
        let p_rel = p.position - xcm;
        let q_rest = rigid_rest_offsets[base_idx+i].xyz;
        ac0 += m*q_rest.x*p_rel;
        ac1 += m*q_rest.y*p_rel;
        ac2 += m*q_rest.z*p_rel;
    }
    var q = rb.quaternion;
    for (var iter = 0; iter < 20; iter++) {
        let r = quat_to_matrix(q);
        let r0 = r[0]; let r1 = r[1]; let r2 = r[2];
        let num = cross(r0, ac0) + cross(r1, ac1) + cross(r2, ac2);
        let den = abs(dot(r0, ac0) + dot(r1, ac1) + dot(r2, ac2)) + 1e-12;
        let omega = num / den;
        let w = length(omega);
        if (w < 1e-12) { break; }
        let axis = omega / w;
        let half_w = w * 0.5;
        let dq = float4(axis*sin(half_w), cos(half_w));
        q = normalize(quat_mul(dq, q));
    }
    rigid_bodies[rigid_id].quaternion = q;
    rigid_bodies[rigid_id].xcm = xcm;
    let r_final = quat_to_matrix(q);
    for (var i = 0u; i < n; i++) {
        let p_idx = rigid_particle_indices[base_idx+i];
        var p = particles[p_idx];
        if (p.inv_mass == 0.0) { continue; }
        p.position = mul(rigid_rest_offsets[base_idx+i].xyz, r_final) + xcm;
        particles[p_idx] = p;
    }
}

[shader("compute")]
[numthreads(256, 1, 1)]
void pack(uint3 id : SV_DispatchThreadID) {
    if (id.x >= transfer.count) { return; }
    let i = id.x;
    let j = transfer.offset + i;
    let new_axis = float3x3(transfer.new_x.xyz, transfer.new_y.xyz, transfer.new_z.xyz);
    Particle p;
    float4 previous;
    if (transfer.reset != 0u) {
        let q = local_positions[i];
        let world = mul(q.xyz, new_axis) + transfer.new_origin.xyz;
        p.position = world; p.inv_mass = q.w; p.velocity = float3(0.0); p.phase = transfer.phase; p.prev_position = world; p.pad = 0.0;
        previous = float4(world, q.w);
    } else {
        p = instance_particles[i];
        p.phase = transfer.phase;
        previous = instance_previous[i];
    }
    if (p.inv_mass == 0.0) {
        p.position = mul(local_targets[i].xyz, new_axis) + transfer.new_origin.xyz;
        p.velocity = float3(0.0);

        p.prev_position = p.position;
    }
    particles[j] = p;
    render_previous[j] = previous;
}

[shader("compute")]
[numthreads(256, 1, 1)]
void snapshot(uint3 id : SV_DispatchThreadID) {
    if (id.x >= params.particle_count) { return; }
    let p = particles[id.x];
    render_previous[id.x] = float4(p.position, p.inv_mass);
}

[shader("compute")]
[numthreads(256, 1, 1)]
void scatter(uint3 id : SV_DispatchThreadID) {
    if (id.x >= transfer.count) { return; }
    let i = id.x;
    let j = transfer.offset + i;
    let p = particles[j];
    let previous = render_previous[j];
    instance_particles[i] = p;
    instance_previous[i] = previous;
    let inv = float3x3(transfer.inv_x.xyz, transfer.inv_y.xyz, transfer.inv_z.xyz);
    local_positions[i] = float4(mul((p.position - transfer.new_origin.xyz), inv), p.inv_mass);
    local_previous[i] = float4(mul((previous.xyz - transfer.new_origin.xyz), inv), p.inv_mass);
}
