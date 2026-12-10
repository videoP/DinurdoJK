// Split Radiance Cascades world-space probe cache: a port of Chandra
// (github.com/entropylost/chandra, arXiv 2607.20384) src/cache.rs and
// src/table.rs, plus the yesod helpers they use (pcg3d, r2, morton2,
// Spherical/Octahedral encoders). Copied with the author's permission.
// Substitutions (WGSL has no NaN tests, warp ops or CPU readback):
//  * radiance/base_radiance store w = 1 for a valid value instead of NaN.
//  * insertion checks the freelist end (Chandra reads past it on overflow).
// The bindings live in split_bindings.wgsl under group SPLIT_GROUP.
const SPLIT_NONE: u32 = 0xffffffffu;
const SPLIT_INVALID_KEY: u64 = 0xfffffffffffffffflu;
const SPLIT_OFFSET: u32 = 131072u; // cache.rs OFFSET = 1 << 17
const SPLIT_TAU: f32 = 6.283185307179586;
// split_state layout (per table t / cascade c, at most 8):
const ST_FREE: u32 = 0u;       // freelist_index
const ST_LAST: u32 = 8u;       // last_occupied_index
const ST_TOTAL: u32 = 16u;     // total_occupied
const ST_FREE_END: u32 = 24u;  // freelist size after build_freelists (overflow guard)
const ST_NEXT_MAX: u32 = 32u;  // next_max_cascade_ray_direction
const ST_COUNT: u32 = 40u;     // max_probes[c] (Chandra reads it back to the CPU)
// Chandra RcConfig defaults that are compile-time here: base_angular_resolution
// 4 (8x4 spherical grid, 32 directions), merge_nearest false,
// increased_base_resolution true, terminate_deposit true,
// interpolation_exponent 1, use_quality_weight true.
const SPLIT_BASE_DIRS: u32 = 32u;

struct SplitParams {
    view_pos: vec4<f32>,
    screen: vec2<u32>,
    cascade: u32,
    tick: u32,
    log2_probes: u32,
    num_cascades: u32,
    entry_capacity: u32,
    total_probes: u32,
    base_grid_size: f32,
    base_radius: f32,
    blending_log2: f32, // log2(blending_radius)
    c0_len: f32,
    length_scale: f32,
    quality_decay: f32,
    min_direction_weight: f32,
    normal_bias: f32,
    max_lifetime: u32,
    secondary_lifetime: u32,
    flags: u32, // 1: total reset in build_freelists
    cm1_len: f32,
};
struct SplitEntry { key: atomic<u64>, index: atomic<u32>, pad: u32 };
struct SplitProbe { position: vec4<u32>, cascade: u32 }; // xyz cell, w lod
struct SplitNode { probe: SplitProbe, data_offset: u32, index: u32 };

// ---- yesod helpers ----
fn split_pcg3d(v0: vec3<u32>) -> vec3<u32> {
    var v = v0 * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> vec3<u32>(16u);
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return v;
}
fn split_pcg3df(v: vec3<u32>) -> vec3<f32> { return vec3<f32>(split_pcg3d(v)) / 4294967295.0; }
// rand.rs r2: t * (u32)(ig * 2^32), ig = 1 / plastic number.
fn split_r2(t: u32) -> vec2<f32> { return vec2<f32>(t * vec2<u32>(3242174889u, 2447445413u)) / 4294967296.0; }
fn split_morton_part(x0: u32) -> u32 {
    var x = (x0 | (x0 << 8u)) & 0x00FF00FFu;
    x = (x | (x << 4u)) & 0x0F0F0F0Fu;
    x = (x | (x << 2u)) & 0x33333333u;
    return (x | (x << 1u)) & 0x55555555u;
}
fn split_morton_compact(x0: u32) -> u32 {
    var x = (x0 | (x0 >> 1u)) & 0x33333333u;
    x = (x | (x >> 2u)) & 0x0F0F0F0Fu;
    x = (x | (x >> 4u)) & 0x00FF00FFu;
    return (x | (x >> 8u)) & 0x0000FFFFu;
}
fn split_morton_encode(a: vec2<u32>) -> u32 { return split_morton_part(a.x) | (split_morton_part(a.y) << 1u); }
fn split_morton_decode(b: u32) -> vec2<u32> {
    return vec2<u32>(split_morton_compact(b & 0x55555555u), split_morton_compact((b >> 1u) & 0x55555555u));
}
fn split_sph_encode(d: vec3<f32>) -> vec2<f32> { return vec2<f32>(fract(atan2(d.y, d.x) / SPLIT_TAU), d.z * 0.5 + 0.5); }
fn split_sph_decode(uv: vec2<f32>) -> vec3<f32> {
    let h = uv.x * SPLIT_TAU;
    let c = uv.y * 2.0 - 1.0;
    let s = sqrt(max(0.0, 1.0 - c * c));
    return vec3<f32>(cos(h) * s, sin(h) * s, c);
}
fn split_project_line(uv: vec2<f32>) -> vec3<f32> { return split_sph_decode(vec2<f32>(uv.x * 0.5, uv.y)); }
fn split_signum(v: vec2<f32>) -> vec2<f32> { return select(vec2<f32>(-1.0), vec2<f32>(1.0), v >= vec2<f32>(0.0)); }
fn split_oct_encode(d: vec3<f32>) -> vec2<f32> {
    let n = d / (abs(d.x) + abs(d.y) + abs(d.z));
    var e = n.xy;
    if (n.z < 0.0) { e = (1.0 - abs(n.yx)) * split_signum(n.xy); }
    return e * 0.5 + 0.5;
}
fn split_oct_decode(uv: vec2<f32>) -> vec3<f32> {
    let v = uv * 2.0 - 1.0;
    let f = 1.0 - abs(v.x) - abs(v.y);
    var n = v;
    if (f < 0.0) { n = (1.0 - abs(v.yx)) * split_signum(v); }
    return normalize(vec3<f32>(n, f));
}
fn split_next_down(x: f32) -> f32 { return bitcast<f32>(bitcast<u32>(x) - 1u); }

// ---- table.rs ----
fn split_hash(key: u64) -> u32 { return split_pcg3d(vec3<u32>(u32(key >> 32u), u32(key), 937u)).x; }
// get_index_offset == table_data_start: base + base/4 + base/16 + ...
fn split_index_offset(c: u32) -> u32 {
    return (0x55555555u & ((1u << (2u * c)) - 1u)) << (split.log2_probes - 2u * c + 2u);
}
fn split_table_of(data_index: u32) -> u32 {
    var t = 0u;
    for (var i = 1u; i < split.num_cascades; i++) {
        if (data_index >= split_index_offset(i)) { t = i; } else { break; }
    }
    return t;
}
// entry_capacity is 4 * base_probes, a power of two: `& (cap - 1)` equals
// Chandra's `% entry_capacity`.
fn split_table_get(key: u64, table: u32) -> u32 {
    let cap = split.entry_capacity;
    let mask = cap - 1u;
    let base = cap * table;
    var slot = split_hash(key) & mask;
    for (var n = 0u; n < cap; n++) {
        let k = atomicLoad(&split_entries[base + slot].key);
        if (k == key) { return atomicLoad(&split_entries[base + slot].index); }
        if (k == SPLIT_INVALID_KEY) { break; }
        slot = (slot + 1u) & mask;
    }
    return SPLIT_NONE;
}
// HashTable::insert. A weak CAS may fail spuriously with the slot still
// empty; retry the same slot then. `index` NONE allocates from the freelist.
fn split_table_insert(key: u64, table: u32, fixed_index: u32) {
    let cap = split.entry_capacity;
    let mask = cap - 1u;
    let base = cap * table;
    var slot = split_hash(key) & mask;
    for (var n = 0u; n < cap + 64u; n++) {
        let r = atomicCompareExchangeWeak(&split_entries[base + slot].key, SPLIT_INVALID_KEY, key);
        if (r.exchanged) {
            if (fixed_index != SPLIT_NONE) {
                atomicStore(&split_entries[base + slot].index, fixed_index);
            } else {
                let f = atomicAdd(&split_state[ST_FREE + table], 1u);
                if (f < atomicLoad(&split_state[ST_FREE_END + table])) {
                    let index = split_freelist[f];
                    atomicStore(&split_entries[base + slot].index, index);
                    split_data_key[index] = key;
                }
            }
            return;
        }
        if (r.old_value == key) { return; }
        if (r.old_value != SPLIT_INVALID_KEY) { slot = (slot + 1u) & mask; }
    }
}

// ---- cache.rs ----
fn split_encode(p: vec4<u32>) -> u64 {
    return (u64(p.w & 0x3ffffu) << 54u) | (u64(p.z & 0x3ffffu) << 36u) | (u64(p.y & 0x3ffffu) << 18u) | u64(p.x & 0x3ffffu);
}
fn split_decode(key: u64, cascade: u32) -> SplitProbe {
    return SplitProbe(vec4<u32>(u32(key & 0x3fffflu), u32((key >> 18u) & 0x3fffflu),
        u32((key >> 36u) & 0x3fffflu), u32(key >> 54u)), cascade);
}
fn split_shift_up(p: SplitProbe, d: u32) -> SplitProbe {
    return SplitProbe(vec4<u32>(p.position.xyz >> vec3<u32>(d), p.position.w), p.cascade + d);
}
fn split_corner(i: u32) -> vec3<u32> { return vec3<u32>(i & 1u, (i >> 1u) & 1u, i >> 2u); }
// Probe::next_trilinear: the 8 parents interpolating this probe, with the
// 0.75/0.25 per-axis weights of a probe at 1/4 or 3/4 of its parent cell.
fn split_next_trilinear(p: SplitProbe, i: u32) -> SplitProbe {
    let base = split_shift_up(SplitProbe(vec4<u32>(p.position.xyz - 1u, p.position.w), p.cascade), 1u);
    return SplitProbe(vec4<u32>(base.position.xyz + split_corner(i), base.position.w), base.cascade);
}
fn split_next_trilinear_weight(p: SplitProbe, i: u32) -> f32 {
    let inv = (~p.position.xyz) & vec3<u32>(1u);
    let j = inv.x | (inv.y << 1u) | (inv.z << 2u);
    let ones = countOneBits(i ^ j);
    return pow(0.25, f32(ones)) * pow(0.75, f32(3u - ones));
}
fn split_last_nearest(p: SplitProbe, i: u32) -> SplitProbe {
    return SplitProbe(vec4<u32>((p.position.xyz << vec3<u32>(1u)) + split_corner(i), p.position.w), p.cascade - 1u);
}
fn split_spacing(lod: u32, cascade: u32) -> f32 { return split.base_grid_size * f32(1u << (cascade + lod)); }
fn split_quantize(pos: vec3<f32>, lod: u32, cascade: u32) -> SplitProbe {
    let q = vec3<i32>(floor(pos / split_spacing(lod, 0u)));
    return split_shift_up(SplitProbe(vec4<u32>(bitcast<vec3<u32>>(q) + SPLIT_OFFSET, lod), 0u), cascade);
}
struct SplitTrilinear { base: vec3<u32>, fract: vec3<f32> };
fn split_quantize_trilinear(pos: vec3<f32>, lod: u32, cascade: u32) -> SplitTrilinear {
    let s = split_spacing(lod, cascade);
    return SplitTrilinear(split_quantize(pos - s / 2.0, lod, cascade).position.xyz, fract(pos / s - 0.5));
}
fn split_trilinear_weight(t: SplitTrilinear, i: u32) -> f32 {
    let w = select(1.0 - t.fract, t.fract, split_corner(i) == vec3<u32>(1u));
    return w.x * w.y * w.z;
}
fn split_dirs(cascade: u32) -> u32 { return SPLIT_BASE_DIRS << (2u * cascade); }
fn split_grid(cascade: u32) -> vec2<u32> { return vec2<u32>(8u << cascade, 4u << cascade); }
fn split_grid_to_linear(g: vec2<u32>, cascade: u32) -> u32 { return split_morton_encode(g % split_grid(cascade)); }
fn split_dir_to_linear(encoded: vec2<f32>, cascade: u32) -> u32 {
    let size = vec2<f32>(split_grid(cascade));
    let g = vec2<u32>(encoded * vec2<f32>(split_next_down(size.x), split_next_down(size.y)));
    return split_grid_to_linear(g, cascade);
}
fn split_linear_to_dir(index: u32, cascade: u32) -> vec3<f32> {
    return split_sph_decode((vec2<f32>(split_morton_decode(index)) + 0.5) / vec2<f32>(split_grid(cascade)));
}
fn split_load_index(p: SplitProbe, index: u32) -> SplitNode {
    var offset = 0u;
    if (index != SPLIT_NONE) {
        offset = p.cascade * (SPLIT_BASE_DIRS << split.log2_probes)
            + (index - split_index_offset(p.cascade)) * split_dirs(p.cascade);
    }
    return SplitNode(p, offset, index);
}
fn split_get(p: SplitProbe) -> SplitNode {
    return split_load_index(p, split_table_get(split_encode(p.position), p.cascade));
}
fn split_insert(p: SplitProbe) { split_table_insert(split_encode(p.position), p.cascade, SPLIT_NONE); }
fn split_get_occupied(cascade: u32, i: u32) -> SplitNode {
    let index = split_index_offset(cascade) + i;
    let key = split_data_key[index];
    if (key == SPLIT_INVALID_KEY) {
        return SplitNode(SplitProbe(vec4<u32>(0u), cascade), 0u, SPLIT_NONE);
    }
    return split_load_index(split_decode(key, cascade), index);
}
fn split_capacity(cascade: u32) -> u32 { return (1u << split.log2_probes) >> (2u * cascade); }
fn split_estimate_lod(pos: vec3<f32>) -> u32 {
    let d = abs(pos - split.view_pos.xyz);
    let radius = max(d.x, max(d.y, d.z));
    return u32(ceil(max(log2(radius / split.base_radius), 0.0)));
}
// HashCache::iter_lods: one LOD, or two blended across the outer
// log2(blending_radius) of each LOD shell. Returns (count, lower lod, weight).
struct SplitLods { count: u32, lod: u32, weight: f32 };
fn split_iter_lods(pos: vec3<f32>) -> SplitLods {
    if (split.blending_log2 <= 0.0) { return SplitLods(1u, split_estimate_lod(pos), 1.0); }
    let d = abs(pos - split.view_pos.xyz);
    let radius = max(d.x, max(d.y, d.z));
    let lod_index = max(log2(radius / split.base_radius), -0.9);
    let blending = min(1.0, (1.0 - fract(lod_index)) / split.blending_log2);
    return SplitLods(select(2u, 1u, blending >= 1.0), u32(ceil(lod_index)), blending);
}
fn split_lod_weight(l: SplitLods, i: u32) -> f32 { return select(1.0 - l.weight, l.weight, i == 0u); }
// HashCache::deposit. Deposits are (0,0,0,1) for a cascade the ray passes
// and (rgb,0) at its hit cascade; adding 0.0 is the identity, so zero
// components skip their atomic (atomic throughput dominated the ray passes).
fn split_deposit(offset: u32, fluence: vec4<f32>) {
    if (fluence.x != 0.0) { atomicAdd(&split_fluence[offset * 4u], fluence.x); }
    if (fluence.y != 0.0) { atomicAdd(&split_fluence[offset * 4u + 1u], fluence.y); }
    if (fluence.z != 0.0) { atomicAdd(&split_fluence[offset * 4u + 2u], fluence.z); }
    if (fluence.w != 0.0) { atomicAdd(&split_fluence[offset * 4u + 3u], fluence.w); }
    atomicAdd(&split_weights[offset], 1.0);
}
// splat.rs irradiance atlas: one (6 + 2)^2 octahedral tile per c0 table slot.
const SPLIT_IRR_RES: u32 = 6u;
fn split_tile_origin(index: u32) -> vec2<u32> {
    let x_size = 1u << (split.log2_probes / 2u);
    return vec2<u32>(index % x_size, index / x_size) * (SPLIT_IRR_RES + 2u);
}
fn split_flat(wid: vec3<u32>, nwg: vec3<u32>, lid: u32) -> u32 { return (wid.x + wid.y * nwg.x) * 64u + lid; }
