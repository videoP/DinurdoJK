// Split RC ray generation, tracing and deposit: Chandra
// src/algorithm/trace.rs (compute_rays, compute_secondary_rays,
// compute_deposit_ray) fused with rc.rs deposit_split, and rc.rs
// sample_secondary. Concatenated after trace.wgsl, emitters.wgsl,
// split_cache.wgsl and split_bindings.wgsl (group 1). Hit radiance comes
// from trace.wgsl shade() (CoreData::get_emission's role).
// Substitutions: receivers come from depth reconstruction, so the ray start
// is offset by split.normal_bias along the normal instead of yesod
// offset_ray (an exact-hit epsilon); the deposit runs in the tracing thread
// instead of through a ray buffer.

// Previous frame's irradiance atlas (split_kernels.wgsl calculate_irradiance).
@group(1) @binding(15) var split_atlas: texture_2d<f32>;
@group(1) @binding(16) var split_atlas_sampler: sampler;
// rc.rs sample_secondary: the cosine-weighted mean of the lod+2 c0 probe's
// base radiance, sum(L * max(dot(d, n), 0)) / sum(max(dot(d, n), 0)) over
// its valid directions. calculate_irradiance stores exactly these two sums
// per octahedral normal texel, from the same (previous frame's) base
// radiance, so read them with one bilinear atlas fetch instead of 32
// scattered radiance reads (Chandra's shade_optimized_32 does the same for
// receivers). Returned as irradiance (pi * mean) because reflected()
// applies albedo / pi.
fn secondary_irradiance(position: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let node = split_get(split_quantize(position, split_estimate_lod(position) + 2u, 0u));
    if (node.index == SPLIT_NONE) { return vec3<f32>(0.0); }
    let uv = vec2<f32>(split_tile_origin(node.index)) + split_oct_encode(n) * f32(SPLIT_IRR_RES) + 1.0;
    let irradiance = textureSampleLevel(split_atlas, split_atlas_sampler, uv / vec2<f32>(textureDimensions(split_atlas)), 0.0);
    return PI * irradiance.xyz / max(irradiance.w, 0.00001);
}

struct SplitRay { radiance: vec3<f32>, t: f32, normal: vec3<f32>, hit: bool };
// World::get_normal_flat: geometric normal facing the ray. Rigid models
// carry no positions in the RC capture, so they use the interpolated normal.
fn split_hit_normal(hit: RayIntersection, dir: vec3<f32>) -> vec3<f32> {
    var n = -dir;
    if (hit.instance_custom_data == STATIC_OPAQUE_ID && hit.geometry_index < scene[0u]) {
        let g = scene[1u] + hit.geometry_index * 2u;
        if (hit.primitive_index < scene[g + 1u]) {
            let t = scene[2u] + (scene[g] + hit.primitive_index) * 4u;
            let pa = v3(scene[t] * 15u); let pb = v3(scene[t + 1u] * 15u); let pc = v3(scene[t + 2u] * 15u);
            let gn = cross(pb - pa, pc - pa);
            if (dot(gn, gn) > 1e-12) { n = normalize(gn); }
        }
    } else if (hit.instance_custom_data >= RIGID_ID_BASE && hit.instance_custom_data < STATIC_OPAQUE_ID) {
        let id = hit.instance_custom_data - RIGID_ID_BASE;
        if (id < rigid[0u] && hit.geometry_index == 0u) {
            let record = 4u + id * 4u;
            if (hit.primitive_index < rigid[record + 2u]) {
                let data = rigid[1u]; let v = data + rigid[record];
                let tri = data + rigid[record + 1u] + hit.primitive_index * 3u;
                let bary = vec3<f32>(1.0 - hit.barycentrics.x - hit.barycentrics.y, hit.barycentrics);
                let on = rigid_normal(v + rigid[tri] * 5u) * bary.x + rigid_normal(v + rigid[tri + 1u] * 5u) * bary.y
                    + rigid_normal(v + rigid[tri + 2u] * 5u) * bary.z;
                let wn = hit.object_to_world * vec4<f32>(on, 0.0);
                if (dot(wn, wn) > 1e-12) { n = normalize(wn); }
            }
        }
    }
    return select(-n, n, dot(n, dir) < 0.0);
}
// CoreData::get_radiance over [t_min, inf): a hit returns its outgoing
// radiance, a miss the environment (sky source).
fn split_cast(origin: vec3<f32>, dir: vec3<f32>, t_min: f32) -> SplitRay {
    let far = camera.settings.z;
    let hit = closest(origin, dir, t_min, far);
    if ((camera.counts.w & LOCAL_DIRECT) != 0u) {
        var limit = far;
        if (hit.kind != 0u) { limit = hit.t; }
        let e = closest_emitter(origin, dir, t_min, limit);
        if (e.index != NONE) {
            let source = emitters[e.index];
            let n = emitter_normal(source, origin + dir * e.distance);
            return SplitRay(select(vec3<f32>(0), source.radiance.rgb, dot(n, -dir) > 0.0), e.distance, n, true);
        }
    }
    if (hit.kind != 0u) { return SplitRay(shade(hit, origin, dir), hit.t, split_hit_normal(hit, dir), true); }
    var radiance = vec3<f32>(0);
    if ((camera.counts.w & SKY) != 0u) { radiance = sky_radiance(dir); }
    return SplitRay(radiance, 0.0, vec3<f32>(0), false);
}
// compute_deposit_ray + deposit_split: the hit distance selects the cascade
// whose interval contains it; lower cascades see the ray pass (fluence
// transmittance 1), the hit cascade receives its radiance, higher none.
fn split_deposit_ray(world_pos: vec3<f32>, lod: u32, dir: vec3<f32>, ray: SplitRay) {
    let probe = split_quantize(world_pos, lod, 0u);
    let last = split.num_cascades - 1u;
    var hit_cascade = last;
    if (ray.hit) {
        let x = log(ray.t / (split.c0_len * split_spacing(lod, 0u))) / log(split.length_scale);
        hit_cascade = min(u32(ceil(max(x, 0.0))), last);
    }
    let encoded = split_sph_encode(dir);
    for (var c = 0u; c <= hit_cascade; c++) {
        var fluence = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        if (c >= hit_cascade) { fluence = vec4<f32>(ray.radiance, 0.0); }
        let node = split_get(split_shift_up(probe, c));
        if (node.index == SPLIT_NONE) { return; }
        split_deposit(node.data_offset + split_dir_to_linear(encoded, c), fluence);
        // Chandra also adds 1 to probe_quality[node] here. Every ray of a
        // probe hits that one address, which serialised the deposits (the
        // secondary pass's lod+2 probes worst); merge_cache adds the same
        // count from the per-direction weights instead.
    }
}
fn split_pack_normal(n: vec3<f32>) -> u32 {
    let e = vec2<u32>(round(clamp(split_oct_encode(n), vec2<f32>(0.0), vec2<f32>(1.0)) * 32767.0));
    return e.x | (e.y << 15u) | 0x40000000u;
}
fn split_unpack_normal(p: u32) -> vec3<f32> {
    return split_oct_decode(vec2<f32>(f32(p & 0x7fffu), f32((p >> 15u) & 0x7fffu)) / 32767.0);
}
fn split_flip(dir: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return dir * select(-1.0, 1.0, dot(dir, n) >= 0.0); }

@compute @workgroup_size(64)
fn split_compute_rays(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split.screen.x * split.screen.y) { return; }
    let recv = receivers[i];
    if (recv.position.w <= 0.0) { split_hits[i] = vec4<u32>(0u); return; }
    let world_pos = recv.position.xyz;
    let normal = recv.normal.xyz * inverseSqrt(max(dot(recv.normal.xyz, recv.normal.xyz), 1e-12));
    let lod = split_estimate_lod(world_pos);
    let node = split_get(split_quantize(world_pos, lod, 0u));
    if (node.index == SPLIT_NONE) { split_hits[i] = vec4<u32>(0u); return; }
    let offset_index = split_ray_offset[node.index] + atomicAdd(&split_base_ray_index[node.index], 1u);
    let dir = split_flip(split_project_line(fract(split_r2(offset_index)
        + split_pcg3df(vec3<u32>(split.tick, 29u, 968u)).xy)), normal);
    let start = world_pos + normal * split.normal_bias;
    let ray = split_cast(start, dir, split.cm1_len * split_spacing(lod, 0u));
    if (ray.hit) {
        split_hits[i] = vec4<u32>(bitcast<vec3<u32>>(start + dir * ray.t), split_pack_normal(ray.normal));
    } else {
        split_hits[i] = vec4<u32>(0u);
    }
    let lods = split_iter_lods(world_pos);
    for (var k = 0u; k < lods.count; k++) { split_deposit_ray(world_pos, lods.lod + k, dir, ray); }
}
@compute @workgroup_size(64)
fn split_compute_secondary_rays(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split.screen.x * split.screen.y) { return; }
    let h = split_hits[i];
    if ((h.w & 0x40000000u) == 0u) { return; }
    let world_pos = bitcast<vec3<f32>>(h.xyz);
    let normal = split_unpack_normal(h.w);
    let lod = split_estimate_lod(world_pos) + 2u;
    let node = split_get(split_quantize(world_pos, lod, 0u));
    if (node.index == SPLIT_NONE) { return; }
    let dir = split_flip(split_project_line(split_pcg3df(vec3<u32>(i, split.tick, 173u)).xy), normal);
    let ray = split_cast(world_pos + normal * split.normal_bias, dir, split.cm1_len * split_spacing(lod, 0u));
    split_deposit_ray(world_pos, lod, dir, ray);
}
