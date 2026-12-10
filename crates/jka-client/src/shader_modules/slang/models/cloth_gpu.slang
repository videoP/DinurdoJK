// WP02 standalone source candidate; derived from live WGSL and composed helpers.
// See RESULTS.md for origin, ABI and unverified backend status.
struct Params {
    float dt;
    float gravity;
    uint particle_count;
    uint constraint_count;
    float damping;
    float max_speed;
    uint collider_count;
    uint render_count;
    float3 inertia;
    float max_travel;
    float3 wind;
    float inv_substeps;
    uint tri_count;
    uint bone_count;
    float flip;
    float blend;
    uint substeps;
    uint iterations;
    uint group_count;
    uint driver_count;
    float influence;
    float pad0;
    float pad1;
    float pad2;
};

struct ClothDraw {
    float4 axis0;
    float4 axis1;
    float4 axis2;
    float4 origin;
    float4 color;
    float4 uv_xform;
    float4 uv_cross;
    float4 spec_light;
    float4 spec_viewer;
    float4 classic_ambient;
    float4 classic_directed;
    float4 classic_direction;
    float4 classic_sun_directed;
    float4 classic_sun_direction;
    float4 water_bands0;
    float4 water_bands1;
    float4 water_base;
    uint4 params;
};

struct RenderVertex {
    float4 position_uv_x;
    float4 normal_uv_y;
    uint4 bone_indices;
    float4 weights;
    uint4 params;
};

struct BoneMatrix {
    float4 row0;
    float4 row1;
    float4 row2;
};

static const float METRES_PER_JKA_UNIT = 0.0254;
static const uint NO_PARTICLE = 0xffffffffu;
static const uint TICK_THREADS = 256u;

[[vk::binding(0, 0)]] RWStructuredBuffer<RenderVertex> render_in : register(u0, space0);
[[vk::binding(1, 0)]] RWStructuredBuffer<BoneMatrix> bones : register(u1, space0);

[[vk::binding(2, 0)]] RWStructuredBuffer<float4> skinned_render : register(u2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<uint> member_offsets : register(u3, space0);
[[vk::binding(4, 0)]] RWStructuredBuffer<uint> member_list : register(u4, space0);
[[vk::binding(5, 0)]] RWStructuredBuffer<float4> skinned_targets : register(u5, space0);
[[vk::binding(6, 0)]] RWStructuredBuffer<float4> positions : register(u6, space0);
[[vk::binding(7, 0)]] RWStructuredBuffer<float4> predicted : register(u7, space0);
[[vk::binding(8, 0)]] RWStructuredBuffer<float4> velocities : register(u8, space0);
[[vk::binding(9, 0)]] RWStructuredBuffer<float4> constraints : register(u9, space0);
[[vk::binding(10, 0)]] RWStructuredBuffer<float4> colliders : register(u10, space0);
[[vk::binding(11, 0)]] RWStructuredBuffer<float4> cloth_weights : register(u11, space0);
[[vk::binding(12, 0)]] RWStructuredBuffer<uint> indices : register(u12, space0);
[[vk::binding(13, 0)]] RWStructuredBuffer<float4> face_normals : register(u13, space0);
[[vk::binding(14, 0)]] RWStructuredBuffer<uint> vert_tri_counts : register(u14, space0);
[[vk::binding(15, 0)]] RWStructuredBuffer<uint> vert_tri_offsets : register(u15, space0);
[[vk::binding(16, 0)]] RWStructuredBuffer<uint> vert_tri_list : register(u16, space0);
[[vk::binding(17, 0)]] RWStructuredBuffer<float4> particle_normals : register(u17, space0);
[[vk::binding(18, 0)]] RWStructuredBuffer<float4> prev_positions : register(u18, space0);
[[vk::binding(19, 0)]] RWStructuredBuffer<uint> render_to_particle : register(u19, space0);

[[vk::binding(20, 0)]] RWStructuredBuffer<uint> output_words : register(u20, space0);

[[vk::binding(21, 0)]] RWStructuredBuffer<uint4> particle_drivers : register(u21, space0);

[[vk::binding(22, 0)]] RWStructuredBuffer<float4> driver_mats : register(u22, space0);

[[vk::binding(23, 0)]] RWStructuredBuffer<float4> particle_rest : register(u23, space0);

[[vk::binding(24, 0)]] RWStructuredBuffer<uint> driver_particles : register(u24, space0);

[[vk::binding(25, 0)]] RWStructuredBuffer<uint4> constraint_groups : register(u25, space0);

[[vk::binding(0, 1)]] ConstantBuffer<Params> params : register(b0, space1);
[[vk::binding(1, 2)]] ConstantBuffer<ClothDraw> draw : register(b1, space2);

float3 transform_point(BoneMatrix bone, float3 point_) {
    let p = float4(point_, 1.0);
    return float3(dot(bone.row0, p), dot(bone.row1, p), dot(bone.row2, p));
}

float3 transform_vector(BoneMatrix bone, float3 vector_) {
    let v = float4(vector_, 0.0);
    return float3(dot(bone.row0, v), dot(bone.row1, v), dot(bone.row2, v));
}

BoneMatrix fetch_bone(uint index) {

    return bones[min(index, params.bone_count - 1u)];
}

[shader("compute")]
[numthreads(64,  1,  1)]
void cs_skin(uint3 gid : SV_DispatchThreadID) {
    let i = gid.x;
    if (i >= params.render_count) {
        return;
    }
    let input = render_in[i];
    let rp = input.position_uv_x.xyz;
    let w = input.weights;
    let count = input.params.x;

    let p0 = transform_point(fetch_bone(input.bone_indices.x), rp);
    var pos = p0;
    if (count == 2u) {
        let p1 = transform_point(fetch_bone(input.bone_indices.y), rp);
        pos = w.x * (p0 - p1) + p1;
    } else if (count == 3u) {
        let p1 = transform_point(fetch_bone(input.bone_indices.y), rp);
        let p2 = transform_point(fetch_bone(input.bone_indices.z), rp);
        pos = w.x * p0 + w.y * p1 + (1.0 - w.x - w.y) * p2;
    } else if (count >= 4u) {
        let p1 = transform_point(fetch_bone(input.bone_indices.y), rp);
        let p2 = transform_point(fetch_bone(input.bone_indices.z), rp);
        let p3 = transform_point(fetch_bone(input.bone_indices.w), rp);
        pos = w.x * p0 + w.y * p1 + w.z * p2 + (1.0 - w.x - w.y - w.z) * p3;
    }
    let normal = transform_vector(fetch_bone(input.bone_indices.x), input.normal_uv_y.xyz);
    skinned_render[i * 2u] = float4(pos * METRES_PER_JKA_UNIT, 1.0);
    skinned_render[i * 2u + 1u] = float4(normal, 0.0);
}

[shader("compute")]
[numthreads(64,  1,  1)]
void cs_drivers(uint3 gid : SV_DispatchThreadID) {
    let d = gid.x;
    if (d >= params.driver_count) {
        return;
    }
    let p = driver_particles[d];
    let start = member_offsets[p];
    let end = member_offsets[p + 1u];
    var r0 = float4(0.0);
    var r1 = float4(0.0);
    var r2 = float4(0.0);
    for (var m = start; m < end; m++) {
        let input = render_in[member_list[m]];
        let w = input.weights;
        let idx = input.bone_indices;
        let count = min(input.params.x, 4u);
        for (var k = 0u; k < count; k++) {
            let bone = fetch_bone(idx[k]);
            r0 += bone.row0 * w[k];
            r1 += bone.row1 * w[k];
            r2 += bone.row2 * w[k];
        }
    }
    let inv = 1.0 / float(max(end - start, 1u));
    driver_mats[d * 3u] = r0 * inv;
    driver_mats[d * 3u + 1u] = r1 * inv;
    driver_mats[d * 3u + 2u] = r2 * inv;
}

[shader("compute")]
[numthreads(64,  1,  1)]
void cs_gather(uint3 gid : SV_DispatchThreadID) {
    let p = gid.x;
    if (p >= params.particle_count) {
        return;
    }
    let start = member_offsets[p];
    let end = member_offsets[p + 1u];
    var sum = float3(0.0);
    for (var m = start; m < end; m++) {
        sum += skinned_render[member_list[m] * 2u].xyz;
    }
    let authored = sum / float(max(end - start, 1u));

    let rest = particle_rest[p];
    let freedom = rest.w * (1.0 - clamp(params.influence, 0.0, 1.0));
    let drivers = particle_drivers[p * 2u];
    let weights = asfloat(particle_drivers[p * 2u + 1u]);
    var target_pos = authored;
    if (freedom > 0.0 && drivers.w > 0u) {
        let bind = float4(rest.xyz, METRES_PER_JKA_UNIT);
        var attached = float3(0.0);
        for (var k = 0u; k < min(drivers.w, 3u); k++) {
            let d = drivers[k];
            attached += float3(
                dot(driver_mats[d * 3u], bind),
                dot(driver_mats[d * 3u + 1u], bind),
                dot(driver_mats[d * 3u + 2u], bind)
            ) * weights[k];
        }
        target_pos = lerp(authored, attached, freedom);
    }
    skinned_targets[p] = float4(target_pos, 1.0);
}

[shader("compute")]
[numthreads(64,  1,  1)]
void cs_warm_start(uint3 gid : SV_DispatchThreadID) {
    let idx = gid.x;
    if (idx >= params.particle_count) {
        return;
    }
    let w = positions[idx].w;   
    let sk = skinned_targets[idx].xyz;
    positions[idx] = float4(sk, w);
    predicted[idx] = float4(sk, w);
    velocities[idx] = float4(0.0);
    prev_positions[idx] = float4(sk, w);
}

void predict_particle(uint idx) {
    let w = positions[idx].w;

    if (w < 0.001) {
        let target_pos = skinned_targets[idx].xyz;
        positions[idx] = float4(target_pos, 0.0);
        predicted[idx] = float4(target_pos, 0.0);
        velocities[idx] = float4(0.0);
        return;
    }

    var pos = positions[idx].xyz;

    pos -= params.inertia;

    var vel = velocities[idx].xyz;

    vel += float3(0.0, 0.0, params.gravity) * params.dt;
    vel += params.wind * params.dt;

    let speed = length(vel);
    if (speed > params.max_speed) {
        vel *= params.max_speed / speed;
    }

    let p = pos + vel * params.dt;

    predicted[idx] = float4(p, w);
    velocities[idx] = float4(vel, 0.0);
}

void solve_constraint(uint cidx) {
    let a = uint(constraints[cidx].x);
    let b = uint(constraints[cidx].y);
    let rest = constraints[cidx].z;
    let stiffness = constraints[cidx].w;

    let pa = predicted[a].xyz;
    let pb = predicted[b].xyz;
    let wa = predicted[a].w;
    let wb = predicted[b].w;

    let delta = pb - pa;
    let dist = length(delta);

    if (dist < 1e-7) {
        return;
    }

    let w_sum = wa + wb;
    if (w_sum < 1e-7) {
        return;
    }

    let err = (dist - rest) / dist;
    let correction = delta * err * stiffness;

    predicted[a] = float4(pa + correction * (wa / w_sum), wa);
    predicted[b] = float4(pb - correction * (wb / w_sum), wb);
}

void collide_particle(uint idx) {
    let w = predicted[idx].w;
    if (w < 0.001) {
        return;
    }

    var pos = predicted[idx].xyz;
    let skin_pos = skinned_targets[idx].xyz;

    for (var c = 0u; c < params.collider_count; c++) {
        let shape_type = colliders[c * 4u + 1u].w;

        if (shape_type < 0.5) {
            
            let a = colliders[c * 4u].xyz;
            let b = colliders[c * 4u + 1u].xyz;
            let r = colliders[c * 4u].w;
            let ab = b - a;
            let ab2 = dot(ab, ab);

            var t_sk = 0.0;
            if (ab2 > 1e-12) {
                t_sk = clamp(dot(skin_pos - a, ab) / ab2, 0.0, 1.0);
            }
            let closest_sk = a + ab * t_sk;
            let skin_diff = skin_pos - closest_sk;
            let skin_dist = length(skin_diff);

            if (skin_dist > 1e-7) {
                let skin_normal = skin_diff / skin_dist;
                let proj = dot(pos - closest_sk, skin_normal);
                if (proj < r * 0.5) {
                    pos += skin_normal * (r * 0.5 - proj);
                }
            }

            var t = 0.0;
            if (ab2 > 1e-12) {
                t = clamp(dot(pos - a, ab) / ab2, 0.0, 1.0);
            }
            let closest = a + ab * t;
            let diff = pos - closest;
            let dist = length(diff);
            if (dist < r && dist > 1e-7) {
                pos = closest + (diff / dist) * r;
            }
        } else {
            
            let center = colliders[c * 4u].xyz;
            let half_ext = colliders[c * 4u + 1u].xyz;
            let right = colliders[c * 4u + 2u].xyz;
            let up_dir = colliders[c * 4u + 3u].xyz;
            let fwd = cross(right, up_dir);

            let d = pos - center;
            var local_pos = float3(dot(d, right), dot(d, up_dir), dot(d, fwd));

            if (all(abs(local_pos) < half_ext)) {
                let dist_to_face = half_ext - abs(local_pos);
                if (dist_to_face.x <= dist_to_face.y && dist_to_face.x <= dist_to_face.z) {
                    local_pos.x = sign(local_pos.x) * half_ext.x;
                } else if (dist_to_face.y <= dist_to_face.z) {
                    local_pos.y = sign(local_pos.y) * half_ext.y;
                } else {
                    local_pos.z = sign(local_pos.z) * half_ext.z;
                }
                pos = center + right * local_pos.x + up_dir * local_pos.y + fwd * local_pos.z;
            }
        }
    }

    predicted[idx] = float4(pos, w);
}

void update_particle(uint idx) {
    let old_pos = positions[idx].xyz;
    var new_pos = predicted[idx].xyz;
    let w = positions[idx].w;
    let cloth_w = cloth_weights[idx].x;

    if (w < 0.001) {
        return;
    }

    if (params.max_travel > 0.0) {
        let diff = new_pos - skinned_targets[idx].xyz;
        let dist = length(diff);
        let lim = cloth_w * params.max_travel;
        if (lim > 1e-7 && dist > lim) {
            new_pos = skinned_targets[idx].xyz + (diff / dist) * lim;
        }
    }

    var vel = (new_pos - old_pos) / max(params.dt, 1e-7);
    vel *= params.damping;

    if (cloth_w < 0.999) {
        let sub_w = pow(cloth_w, params.inv_substeps);
        new_pos = lerp(skinned_targets[idx].xyz, new_pos, sub_w);
        vel *= sub_w;
    }

    positions[idx] = float4(new_pos, w);
    velocities[idx] = float4(vel, 0.0);
}

[shader("compute")]
[numthreads(256,  1,  1)]
void cs_tick(uint lid : SV_GroupIndex) {
    for (var s = 0u; s < params.substeps; s++) {
        
        for (var i = lid; i < params.particle_count; i += TICK_THREADS) {
            predict_particle(i);
        }
        DeviceMemoryBarrierWithGroupSync();

        for (var iter = 0u; iter < params.iterations; iter++) {
            for (var g = 0u; g < params.group_count; g++) {
                let range = constraint_groups[g];
                for (var c = lid; c < range.y; c += TICK_THREADS) {
                    solve_constraint(range.x + c);
                }
                DeviceMemoryBarrierWithGroupSync();
            }
            if (params.collider_count > 0u) {
                for (var i = lid; i < params.particle_count; i += TICK_THREADS) {
                    collide_particle(i);
                }
                DeviceMemoryBarrierWithGroupSync();
            }
        }

        for (var i = lid; i < params.particle_count; i += TICK_THREADS) {
            update_particle(i);
        }
        DeviceMemoryBarrierWithGroupSync();
    }
}

[shader("compute")]
[numthreads(64,  1,  1)]
void cs_face_normals(uint3 gid : SV_DispatchThreadID) {
    let t = gid.x;
    if (t >= params.tri_count) {
        return;
    }

    let i0 = indices[t * 3u + 0u];
    let i1 = indices[t * 3u + 1u];
    let i2 = indices[t * 3u + 2u];

    let v0 = positions[i0].xyz;
    let n = cross(positions[i1].xyz - v0, positions[i2].xyz - v0) * params.flip;
    face_normals[t] = float4(n, 0.0);
}

[shader("compute")]
[numthreads(64,  1,  1)]
void cs_vertex_normals(uint3 gid : SV_DispatchThreadID) {
    let idx = gid.x;
    if (idx >= params.particle_count) {
        return;
    }

    let count = vert_tri_counts[idx];
    let offset = vert_tri_offsets[idx];
    var normal = float3(0.0);
    for (var t = 0u; t < count; t++) {
        normal += face_normals[vert_tri_list[offset + t]].xyz;
    }
    let nl = dot(normal, normal);
    if (nl > 1e-8) {
        normal = normal * rsqrt(nl);
    } else {
        normal = float3(0.0, 0.0, 1.0);
    }
    particle_normals[idx] = float4(normal, 0.0);
}

float3 model_to_world(float3 model_position) {
    return draw.origin.xyz
        + draw.axis0.xyz * model_position.x
        + draw.axis1.xyz * model_position.y
        + draw.axis2.xyz * model_position.z;
}

float3 model_vector_to_world(float3 v) {
    return draw.axis0.xyz * v.x + draw.axis1.xyz * v.y + draw.axis2.xyz * v.z;
}

float3 jka_to_render(float3 world) {
    return float3(world.x, world.z, -world.y);
}

float srgb_decode(float v) {
    if (v <= 0.04045) {
        return v / 12.92;
    }
    return pow((v + 0.055) / 1.055, 2.4);
}

float specular_alpha(float3 world, float3 world_normal) {
    if (draw.spec_light.w == 0.0) {
        return 1.0;
    }
    let normal = normalize(world_normal);
    let light_dir = normalize(draw.spec_light.xyz - world);
    let reflected = normal * (2.0 * dot(normal, light_dir)) - light_dir;
    let viewer = normalize(draw.spec_viewer.xyz - world);
    let l = dot(reflected, viewer);
    if (l < 0.0) {
        return 0.0;
    }
    let l2 = l * l;
    return min(l2 * l2, 1.0);
}

void write_f32(uint word, float value) {
    output_words[word] = asuint(value);
}

[shader("compute")]
[numthreads(64,  1,  1)]
void cs_output(uint3 gid : SV_DispatchThreadID) {
    let local = gid.x;
    if (local >= draw.params.z) {
        return;
    }
    let global = draw.params.y + local;
    let particle = render_to_particle[global];

    float3 model_m;
    float3 model_normal;
    if (particle == NO_PARTICLE) {
        model_m = skinned_render[global * 2u].xyz;
        model_normal = skinned_render[global * 2u + 1u].xyz;
    } else {
        let current = positions[particle];
        if (current.w < 0.001) {
            
            model_m = skinned_targets[particle].xyz;
        } else {
            model_m = lerp(prev_positions[particle].xyz, current.xyz, params.blend);
        }
        model_normal = particle_normals[particle].xyz;
    }

    let world = model_to_world(model_m / METRES_PER_JKA_UNIT);
    let world_normal = model_vector_to_world(model_normal);
    let render_position = jka_to_render(world);
    var render_normal = jka_to_render(world_normal);
    let nl = dot(render_normal, render_normal);
    render_normal = select(bool3(nl > 1e-12), render_normal * rsqrt(nl), float3(0.0, 1.0, 0.0));

    var color = draw.color;
    if ((draw.params.w & 1u) != 0u) {
        var incoming = 0.0;
        let light_dir = draw.classic_direction.xyz;
        let light_len_sq = dot(light_dir, light_dir);
        if (light_len_sq > 1.0e-8) {
            incoming = max(dot(render_normal, light_dir * rsqrt(light_len_sq)), 0.0);
        }
        var sun_incoming = 0.0;
        let sun_dir = draw.classic_sun_direction.xyz;
        let sun_len_sq = dot(sun_dir, sun_dir);
        if (sun_len_sq > 1.0e-8) {
            sun_incoming = max(dot(render_normal, sun_dir * rsqrt(sun_len_sq)), 0.0);
        }
        var lighting = clamp(
            (draw.classic_ambient.xyz
                + incoming * draw.classic_directed.xyz
                + sun_incoming * draw.classic_sun_directed.xyz) / 255.0,
            float3(0.0),
            float3(1.0)
        );
        if ((draw.params.w & 2u) != 0u) {
            lighting = float3(srgb_decode(lighting.x), srgb_decode(lighting.y), srgb_decode(lighting.z));
        }
        color = float4(color.rgb * lighting, color.a);
    }
    color.a = color.a * specular_alpha(world, world_normal);

    let input = render_in[global];
    let original_uv = float2(input.position_uv_x.w, input.normal_uv_y.w);
    let uv = original_uv * draw.uv_xform.xy + draw.uv_xform.zw
        + float2(original_uv.y * draw.uv_cross.x, original_uv.x * draw.uv_cross.y);

    var wetness = 0.0;
    if (draw.water_base.w > 0.5) {
        let band = clamp((render_position.y - draw.water_base.x) * 0.125, 0.0, 7.0);
        float levels[8] = {draw.water_bands0.x, draw.water_bands0.y, draw.water_bands0.z, draw.water_bands0.w, draw.water_bands1.x, draw.water_bands1.y, draw.water_bands1.z, draw.water_bands1.w};
        let lo = uint(band);
        wetness = lerp(levels[lo], levels[min(lo + 1u, 7u)], frac(band));
    }

    let base = (draw.params.x + local) * 15u;
    write_f32(base + 0u, render_position.x);
    write_f32(base + 1u, render_position.y);
    write_f32(base + 2u, render_position.z);
    write_f32(base + 3u, render_normal.x);
    write_f32(base + 4u, render_normal.y);
    write_f32(base + 5u, render_normal.z);
    write_f32(base + 6u, uv.x);
    write_f32(base + 7u, uv.y);
    write_f32(base + 8u, color.x);
    write_f32(base + 9u, color.y);
    write_f32(base + 10u, color.z);
    write_f32(base + 11u, color.w);
    write_f32(base + 12u, 0.0);
    write_f32(base + 13u, wetness);
    write_f32(base + 14u, 0.0);
}
