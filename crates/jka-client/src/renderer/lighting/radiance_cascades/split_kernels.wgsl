// Split RC cache maintenance, merge and final irradiance: Chandra
// src/algorithm/rc.rs, trace.rs (counts/offsets) and splat.rs
// (calculate_irradiance, copy_irradiance_borders, shade_optimized_32).
// Concatenated after split_cache.wgsl and split_bindings.wgsl (group 0).
// Workgroup shared memory replaces Chandra's warp operations; sums are the
// same, summation order may differ.
struct Receiver { position: vec4<f32>, normal: vec4<f32> }; // position.w > 0: valid
@group(0) @binding(15) var<storage, read> receivers: array<Receiver>;
@group(1) @binding(0) var<storage, read_write> split_args: array<u32>;
@group(1) @binding(1) var split_irradiance_out: texture_storage_2d<rgba16float, write>;
@group(1) @binding(2) var split_irradiance: texture_2d<f32>;
@group(1) @binding(3) var split_sampler: sampler;
@group(1) @binding(4) var<storage, read_write> split_output: array<vec4<f32>>;
const SPLIT_PI: f32 = 3.141592653589793;

fn split_pixels() -> u32 { return split.screen.x * split.screen.y; }
fn split_hit_valid(h: vec4<u32>) -> bool { return (h.w & 0x40000000u) != 0u; }
fn split_hit_position(h: vec4<u32>) -> vec3<f32> { return bitcast<vec3<f32>>(h.xyz); }

// ---- reset_table ----
@compute @workgroup_size(1)
fn reset_state() {
    for (var t = 0u; t < split.num_cascades; t++) {
        atomicStore(&split_state[ST_FREE + t], split_index_offset(t));
        atomicStore(&split_state[ST_LAST + t], split_index_offset(t));
        atomicStore(&split_state[ST_TOTAL + t], 0u);
    }
}
@compute @workgroup_size(64)
fn clear_entries(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split.entry_capacity * split.num_cascades) { return; }
    atomicStore(&split_entries[i].key, SPLIT_INVALID_KEY);
    atomicStore(&split_entries[i].index, SPLIT_NONE);
}
// RcData::build_freelists + HashTable::build_freelists.
@compute @workgroup_size(64)
fn build_freelists(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let d = split_flat(wid, nwg, lid);
    if (d >= split.total_probes) { return; }
    let t = split_table_of(d);
    let key = split_data_key[d];
    var occupied = key != SPLIT_INVALID_KEY;
    if (occupied) {
        let lifetime = atomicLoad(&split_lifetime[d]);
        let quality = atomicLoad(&split_quality[d]) * split.quality_decay;
        if (lifetime == 0u || (split.flags & 1u) != 0u) {
            let node = split_load_index(split_decode(key, t), d);
            for (var i = 0u; i < split_dirs(t); i++) {
                let o = node.data_offset + i;
                atomicStore(&split_fluence[o * 4u], 0.0);
                atomicStore(&split_fluence[o * 4u + 1u], 0.0);
                atomicStore(&split_fluence[o * 4u + 2u], 0.0);
                atomicStore(&split_fluence[o * 4u + 3u], 0.0);
                atomicStore(&split_weights[o], 0.0);
                split_weight_base[o] = 0.0;
            }
            atomicStore(&split_quality[d], 0.0);
            split_data_key[d] = SPLIT_INVALID_KEY;
            occupied = false;
        } else {
            atomicStore(&split_lifetime[d], lifetime - 1u);
            atomicStore(&split_quality[d], quality);
            split_table_insert(key, t, d);
            atomicMax(&split_state[ST_LAST + t], d);
            atomicAdd(&split_state[ST_TOTAL + t], 1u);
        }
    }
    if (!occupied) {
        let f = atomicAdd(&split_state[ST_FREE + t], 1u);
        split_freelist[f] = d;
    }
}
// freelist_index = table_data_start, and the GPU replacement for Chandra's
// max_probes readback: indirect merge/irradiance sizes. Also trace.reset's
// next_max_cascade_ray_direction = 0.
@compute @workgroup_size(1)
fn finish_freelists() {
    for (var t = 0u; t < split.num_cascades; t++) {
        let start = split_index_offset(t);
        atomicStore(&split_state[ST_FREE_END + t], atomicLoad(&split_state[ST_FREE + t]));
        atomicStore(&split_state[ST_FREE + t], start);
        let n = atomicLoad(&split_state[ST_LAST + t]) - start + 1u;
        atomicStore(&split_state[ST_COUNT + t], n);
        let gx = min(n, 32768u);
        split_args[t * 3u] = gx;
        split_args[t * 3u + 1u] = (n + gx - 1u) / gx;
        split_args[t * 3u + 2u] = split_dirs(t) / 32u;
        if (t == 0u) {
            let a = split.num_cascades * 3u;
            split_args[a] = gx; split_args[a + 1u] = (n + gx - 1u) / gx; split_args[a + 2u] = 1u;
        }
    }
    atomicStore(&split_state[ST_NEXT_MAX], 0u);
}
// TraceData::reset (ray_count, base_ray_index).
@compute @workgroup_size(64)
fn reset_rays(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split.total_probes) { return; }
    atomicStore(&split_ray_count[i], 0u);
    if (i < split_capacity(0u)) { atomicStore(&split_base_ray_index[i], 0u); }
}

// ---- probe allocation (rc.rs) ----
@compute @workgroup_size(64)
fn init_probes_base(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split_pixels()) { return; }
    let recv = receivers[i];
    if (recv.position.w <= 0.0) { return; }
    let lods = split_iter_lods(recv.position.xyz);
    for (var k = 0u; k < lods.count; k++) { split_insert(split_quantize(recv.position.xyz, lods.lod + k, 0u)); }
}
@compute @workgroup_size(64)
fn init_probes_secondary(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split_pixels()) { return; }
    let h = split_hits[i];
    if (!split_hit_valid(h)) { return; }
    let p = split_hit_position(h);
    split_insert(split_quantize(p, split_estimate_lod(p) + 2u, 0u));
}
// split.cascade = c - 1: insert the parents of every occupied c - 1 probe.
@compute @workgroup_size(64)
fn init_probes(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split_capacity(split.cascade)) { return; }
    let key = split_data_key[split_index_offset(split.cascade) + i];
    if (key == SPLIT_INVALID_KEY) { return; }
    split_insert(split_shift_up(split_decode(key, split.cascade), 1u));
}
@compute @workgroup_size(64)
fn set_lifetime_base(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split_pixels()) { return; }
    let recv = receivers[i];
    if (recv.position.w <= 0.0) { return; }
    let lods = split_iter_lods(recv.position.xyz);
    for (var k = 0u; k < lods.count; k++) {
        let node = split_get(split_quantize(recv.position.xyz, lods.lod + k, 0u));
        if (node.index != SPLIT_NONE) { atomicStore(&split_lifetime[node.index], split.max_lifetime); }
    }
}
@compute @workgroup_size(64)
fn set_lifetime_secondary(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split_pixels()) { return; }
    let h = split_hits[i];
    if (!split_hit_valid(h)) { return; }
    let p = split_hit_position(h);
    let node = split_get(split_quantize(p, split_estimate_lod(p) + 2u, 0u));
    if (node.index != SPLIT_NONE) { atomicStore(&split_lifetime[node.index], split.secondary_lifetime); }
}
// split.cascade = c - 1.
@compute @workgroup_size(64)
fn set_lifetime(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split_capacity(split.cascade)) { return; }
    let node = split_get_occupied(split.cascade, i);
    if (node.index == SPLIT_NONE) { return; }
    let next = split_get(split_shift_up(node.probe, 1u));
    if (next.index == SPLIT_NONE) { return; }
    atomicMax(&split_lifetime[next.index], atomicLoad(&split_lifetime[node.index]));
}

// ---- ray counts and offsets (trace.rs) ----
@compute @workgroup_size(64)
fn compute_ray_count_base(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split_pixels()) { return; }
    let recv = receivers[i];
    if (recv.position.w <= 0.0) { return; }
    let p = recv.position.xyz;
    let node = split_get(split_quantize(p, split_estimate_lod(p), 0u));
    if (node.index == SPLIT_NONE) { return; }
    atomicAdd(&split_ray_count[node.index], 1u);
}
// split.cascade = c - 1.
@compute @workgroup_size(64)
fn compute_ray_count(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split_capacity(split.cascade)) { return; }
    let node = split_get_occupied(split.cascade, i);
    if (node.index == SPLIT_NONE) { return; }
    let next = split_get(split_shift_up(node.probe, 1u));
    if (next.index == SPLIT_NONE) { return; }
    atomicAdd(&split_ray_count[next.index], atomicLoad(&split_ray_count[node.index]));
}
// split.cascade = last cascade.
@compute @workgroup_size(64)
fn compute_ray_offset_last(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split_capacity(split.cascade)) { return; }
    let node = split_get_occupied(split.cascade, i);
    if (node.index == SPLIT_NONE) { return; }
    split_ray_offset[node.index] = atomicAdd(&split_state[ST_NEXT_MAX], atomicLoad(&split_ray_count[node.index]));
}
// split.cascade = c + 1: hand consecutive ray ranges to the children.
@compute @workgroup_size(64)
fn compute_ray_offset(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split_capacity(split.cascade)) { return; }
    let node = split_get_occupied(split.cascade, i);
    if (node.index == SPLIT_NONE) { return; }
    var offset = split_ray_offset[node.index];
    for (var k = 0u; k < 8u; k++) {
        let lower = split_get(split_last_nearest(node.probe, k));
        if (lower.index != SPLIT_NONE) {
            split_ray_offset[lower.index] = offset;
            offset += atomicLoad(&split_ray_count[lower.index]);
        }
    }
}

// ---- RcData::merge_cache_raw ----
var<workgroup> merge_offset: array<u32, 8>;
var<workgroup> merge_weight: array<f32, 8>;
var<workgroup> merge_radiance: array<vec4<f32>, 32>;
var<workgroup> merge_deposits: array<f32, 32>;
// Indirect: x*y workgroups = max_probes[c] (one probe each), z = directions / 32.
@compute @workgroup_size(32)
fn merge_cache(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let c = split.cascade;
    let last = c + 1u >= split.num_cascades;
    let probe_index = wid.x + wid.y * nwg.x;
    var node = SplitNode(SplitProbe(vec4<u32>(0u), c), 0u, SPLIT_NONE);
    if (probe_index < atomicLoad(&split_state[ST_COUNT + c])) { node = split_get_occupied(c, probe_index); }
    let valid = node.index != SPLIT_NONE;
    if (lid < 8u) {
        var offset = 0u;
        var weight = 0.0;
        if (valid && !last) {
            let next = split_get(split_next_trilinear(node.probe, lid));
            if (next.index != SPLIT_NONE) {
                offset = next.data_offset;
                weight = split_next_trilinear_weight(node.probe, lid) * atomicLoad(&split_quality[next.index]);
            }
        }
        merge_offset[lid] = offset;
        merge_weight[lid] = weight;
    }
    workgroupBarrier();
    let index = wid.z * 32u + lid;
    var radiance = vec4<f32>(0.0);
    var deposits = 0.0;
    if (valid) {
        var total = vec4<f32>(0.0);
        for (var k = 0u; k < 8u; k++) {
            let w = merge_weight[k];
            if (w > 0.0) {
                let r = split_radiance[merge_offset[k] / 4u + index];
                if (r.w > 0.0) { total += w * vec4<f32>(r.rgb, 1.0); }
            }
        }
        let far = total.xyz / max(total.w, 0.00001);
        let d = node.data_offset + index;
        let weight = atomicLoad(&split_weights[d]);
        let wf = vec4<f32>(atomicLoad(&split_fluence[d * 4u]), atomicLoad(&split_fluence[d * 4u + 1u]),
            atomicLoad(&split_fluence[d * 4u + 2u]), atomicLoad(&split_fluence[d * 4u + 3u]));
        let fluence = wf / weight;
        deposits = weight - split_weight_base[d];
        split_weight_base[d] = weight;
        if (split.quality_decay < 1.0 && weight > split.min_direction_weight) {
            atomicStore(&split_fluence[d * 4u], wf.x * split.quality_decay);
            atomicStore(&split_fluence[d * 4u + 1u], wf.y * split.quality_decay);
            atomicStore(&split_fluence[d * 4u + 2u], wf.z * split.quality_decay);
            atomicStore(&split_fluence[d * 4u + 3u], wf.w * split.quality_decay);
            atomicStore(&split_weights[d], weight * split.quality_decay);
            split_weight_base[d] = weight * split.quality_decay;
        }
        if (weight >= 0.0001) { radiance = vec4<f32>(fluence.xyz + far * fluence.w, 1.0); }
    }
    merge_radiance[lid] = radiance;
    merge_deposits[lid] = deposits;
    workgroupBarrier();
    if (valid) {
        let d = node.data_offset + index;
        // probe_quality += this frame's deposits into the node (see
        // split_deposit_ray). Read by lower cascades' merges and by shade,
        // both of which run after this node's merge.
        if (lid == 0u) {
            var count = 0.0;
            for (var k = 0u; k < 32u; k++) { count += merge_deposits[k]; }
            if (count > 0.0) { atomicAdd(&split_quality[node.index], count); }
        }
        if ((lid & 3u) == 0u) {
            let s = (merge_radiance[lid] + merge_radiance[lid + 1u]) + (merge_radiance[lid + 2u] + merge_radiance[lid + 3u]);
            split_radiance[d / 4u] = vec4<f32>(s.xyz / max(s.w, 1e-30), select(0.0, 1.0, s.w > 0.0));
        }
        if (c == 0u) { split_base_radiance[d] = radiance; }
    }
}

// ---- SplatData::calculate_irradiance + copy_irradiance_borders ----
// One c0 probe per workgroup. Its 32 directions are summed per octahedral
// texel (6x6) and the 1-texel border is filled by the octahedral mirror.
// Chandra's border copy reads res+2-w (and the opposite border corner),
// one texel off; this uses the standard mirror res+1-w and the opposite
// interior corner.
var<workgroup> irr_radiance: array<vec4<f32>, 32>;
var<workgroup> irr_tile: array<vec4<f32>, 36>;
@compute @workgroup_size(64)
fn calculate_irradiance(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let probe_index = wid.x + wid.y * nwg.x;
    var node = SplitNode(SplitProbe(vec4<u32>(0u), 0u), 0u, SPLIT_NONE);
    if (probe_index < atomicLoad(&split_state[ST_COUNT])) { node = split_get_occupied(0u, probe_index); }
    let valid = node.index != SPLIT_NONE;
    if (lid < 32u) {
        var r = vec4<f32>(0.0);
        if (valid) {
            let b = split_base_radiance[node.data_offset + lid];
            if (b.w > 0.0) { r = vec4<f32>(b.rgb, 1.0); }
        }
        irr_radiance[lid] = r;
    }
    workgroupBarrier();
    if (lid < 36u) {
        let texel = vec2<u32>(lid % SPLIT_IRR_RES, lid / SPLIT_IRR_RES);
        let out_dir = split_oct_decode((vec2<f32>(texel) + 0.5) / f32(SPLIT_IRR_RES));
        var sum = vec4<f32>(0.0);
        for (var k = 0u; k < 32u; k++) {
            sum += irr_radiance[k] * max(dot(out_dir, split_linear_to_dir(k, 0u)), 0.0);
        }
        irr_tile[lid] = sum;
    }
    workgroupBarrier();
    if (valid) {
        let res = SPLIT_IRR_RES;
        let x = lid % 8u; let y = lid / 8u;
        var src = vec2<u32>(x, y);
        let edge_x = x == 0u || x == res + 1u;
        let edge_y = y == 0u || y == res + 1u;
        if (edge_x && edge_y) {
            src = vec2<u32>(select(1u, res, x == 0u), select(1u, res, y == 0u));
        } else if (edge_y) {
            src = vec2<u32>(res + 1u - x, select(res, 1u, y == 0u));
        } else if (edge_x) {
            src = vec2<u32>(select(res, 1u, x == 0u), res + 1u - y);
        }
        let value = irr_tile[(src.x - 1u) + (src.y - 1u) * res];
        textureStore(split_irradiance_out, vec2<i32>(split_tile_origin(node.index) + vec2<u32>(x, y)), value);
    }
}

// ---- SplatData::shade_optimized_32 (+ get_radiance) ----
// Output is irradiance E = pi * (cosine-weighted mean radiance), the unit
// the receiver pack and RC display consume (core.wgsl resolve_diffuse).
@compute @workgroup_size(64)
fn shade(@builtin(workgroup_id) wid: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>, @builtin(local_invocation_index) lid: u32) {
    let i = split_flat(wid, nwg, lid);
    if (i >= split_pixels()) { return; }
    let recv = receivers[i];
    if (recv.position.w <= 0.0) { split_output[i] = vec4<f32>(0.0); return; }
    let pos = recv.position.xyz;
    let n = recv.normal.xyz * inverseSqrt(max(dot(recv.normal.xyz, recv.normal.xyz), 1e-12));
    let size = vec2<f32>(textureDimensions(split_irradiance));
    let dir = split_oct_encode(n) * f32(SPLIT_IRR_RES) + 1.0;
    var result = vec4<f32>(0.0);
    let lods = split_iter_lods(pos);
    for (var k = 0u; k < lods.count; k++) {
        let lod = lods.lod + k;
        let lod_weight = split_lod_weight(lods, k);
        let tri = split_quantize_trilinear(pos, lod, 0u);
        for (var j = 0u; j < 8u; j++) {
            let node = split_get(SplitProbe(vec4<u32>(tri.base + split_corner(j), lod), 0u));
            if (node.index != SPLIT_NONE) {
                let uv = vec2<f32>(split_tile_origin(node.index)) + dir;
                let irradiance = textureSampleLevel(split_irradiance, split_sampler, uv / size, 0.0);
                result += irradiance * split_trilinear_weight(tri, j) * lod_weight * atomicLoad(&split_quality[node.index]);
            }
        }
    }
    split_output[i] = vec4<f32>(SPLIT_PI * result.rgb / max(result.w, 0.00001), 1.0);
}
