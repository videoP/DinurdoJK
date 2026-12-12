// Static surfel reconstruction; same four RNM layers as the reference bake.
// No ray queries, no gameplay receiver changes. Interpolate only CPU-approved
// chart-connected samples, ignoring invalid or not-yet-sampled anchors.
const NONE:u32=0xffffffffu;
struct BakeParams {
    counts: vec4<u32>, // texel count, window start (packed: work range count), window count, rays per texel
    page: vec4<u32>, // width, height, pages, tick
    settings: vec4<f32>, // x normal bias, y trace distance
    packed: vec4<u32>, // tile columns, padded page stride xy
    borders: vec4<u32>, // start, count of borders owned by this window
};
// position.w: page | same-surface 3x3 neighbour mask << 8 (bit (dy+1)*3+(dx+1));
// normal.w: x | y << 16.
struct BakeTexel { position: vec4<f32>, normal: vec4<f32> };
@group(1) @binding(0) var<uniform> bake: BakeParams;
@group(1) @binding(1) var<storage, read> bake_texels: array<BakeTexel>;
// Per texel: [0] flat rgb sum with ray count in w, [1..3] basis rgb sums;
// [1].w counts rays that hit a back face.
@group(1) @binding(2) var<storage, read_write> bake_accum: array<vec4<f32>>;
// pages * width * height: covered texel index, or the nearest covered texel
// for chart borders, else NONE.
@group(1) @binding(4) var<storage, read> bake_texel_index: array<u32>;
@group(1) @binding(5) var<storage, read> bake_pages: array<u32>;
@group(1) @binding(6) var bake_output: texture_storage_2d_array<rgba16float, write>;
// Chart border texels: x page, y x | y << 16, z source texel.
@group(1) @binding(7) var<storage, read> bake_dilate: array<vec4<u32>>;
// Packed bake work: same receiver-range list as rnm_bake.wgsl.
struct BakeWorkRanges { ranges: array<vec4<u32>, 1024> };
@group(1) @binding(18) var<uniform> bake_work: BakeWorkRanges;
fn bake_work_range(k: u32) -> vec2<u32> {
    let v = bake_work.ranges[k / 2u];
    return select(v.xy, v.zw, (k & 1u) != 0u);
}
fn bake_work_index(w: u32) -> u32 {
    var lo = 0u;
    var hi = bake.counts.y;
    for (var step = 0u; step < 12u; step++) {
        if (lo >= hi) { break; }
        let mid = (lo + hi) / 2u;
        if (bake_work_range(mid).y <= w) { lo = mid + 1u; } else { hi = mid; }
    }
    let begin = select(0u, bake_work_range(max(lo, 1u) - 1u).y, lo > 0u);
    return bake_work_range(lo).x + (w - begin);
}


// Irradiance = 2 pi * mean(L * cosine / (0.5 + z)) for the mixture pdf.
fn bake_irradiance(i: u32, layer: u32) -> vec3<f32> {
    let count = bake_accum[i * 4u].w;
    if (count <= 0.0) { return vec3<f32>(0.0); }
    return bake_accum[i * 4u + layer].rgb * (6.283185307179586 / count);
}
// A texel whose rays start inside or on the seam of other geometry sees its
// back faces (and the space behind it). Unity's Progressive Lightmapper
// "Backface Tolerance" (default 0.9: that share of rays must hit front
// faces) discards such texels; they take their valid neighbours' value.
fn bake_valid(i: u32) -> bool {
    let count = bake_accum[i * 4u].w;
    return count > 0.0 && bake_accum[i * 4u + 1u].w <= 0.1 * count;
}
struct BakeLayers { l: array<vec3<f32>, 4> };
fn bake_resolved(i: u32) -> BakeLayers {
    var out: BakeLayers;
    if (bake_valid(i)) {
        for (var k = 0u; k < 4u; k++) { out.l[k] = bake_irradiance(i, k); }
        return out;
    }
    let texel = bake_texels[i];
    let page = bitcast<u32>(texel.position.w) & 0xffu;
    let mask = bitcast<u32>(texel.position.w) >> 8u;
    let packed = bitcast<u32>(texel.normal.w);
    let xy = vec2<i32>(i32(packed & 0xffffu), i32(packed >> 16u));
    // Same surface only (mask built on the CPU): q3map2 filters each
    // surface's own raw lightmap; atlas neighbours across a chart edge are
    // unrelated surfaces.
    var used = 0.0;
    for (var dy = -1; dy <= 1; dy++) { for (var dx = -1; dx <= 1; dx++) {
        let p = xy + vec2<i32>(dx, dy);
        if (any(p < vec2<i32>(0)) || any(p >= vec2<i32>(bake.page.xy))) { continue; }
        let j = bake_texel_index[(page * bake.page.y + u32(p.y)) * bake.page.x + u32(p.x)];
        if ((mask & (1u << u32((dy + 1) * 3 + (dx + 1)))) == 0u) { continue; }
        if (j == NONE || j == i || !bake_valid(j)) { continue; }
        for (var k = 0u; k < 4u; k++) { out.l[k] += bake_irradiance(j, k); }
        used += 1.0;
    }}
    if (used > 0.0) {
        for (var k = 0u; k < 4u; k++) { out.l[k] /= used; }
    } else {
        for (var k = 0u; k < 4u; k++) { out.l[k] = bake_irradiance(i, k); }
    }
    return out;
}
fn bake_store(page: u32, xy: vec2<u32>, layers: BakeLayers) {
    for (var layer = 0u; layer < 4u; layer++) {
        let slot=page*4u+layer;
        let value=vec4<f32>(min(layers.l[layer],vec3<f32>(65504.0)),1.0);
        let tile=vec2<u32>(slot%bake.packed.x,slot/bake.packed.x)*bake.packed.yz;
        textureStore(bake_output,vec2<i32>(tile+xy),0,value);
    }
}
@group(1) @binding(17) var<storage,read> shared_blends:array<vec4<u32>>;
@compute @workgroup_size(64)
fn bake_fill_shared(@builtin(global_invocation_id) id:vec3<u32>, @builtin(num_workgroups) nwg:vec3<u32>) {
    let w=id.x+id.y*nwg.x*64u;
    if (w>=bake.borders.y) {return;}
    bake_fill_shared_receiver(bake.borders.x+w);
}
@compute @workgroup_size(64)
fn bake_fill_shared_packed(@builtin(global_invocation_id) id:vec3<u32>, @builtin(num_workgroups) nwg:vec3<u32>) {
    let w=id.x+id.y*nwg.x*64u;
    if (w>=bake.borders.y) {return;}
    bake_fill_shared_receiver(bake_work_index(w));
}
fn bake_fill_shared_receiver(index:u32) {
    let d=bake_dilate[index];
    let xy=vec2<u32>(d.y&65535u,d.y>>16u);
    var layers:BakeLayers;
    var sum=0.0;
    if (d.w!=0u) {
        let anchors=shared_blends[d.w-1u];
        for (var j=0u;j<4u;j++) {
            let i=anchors[j];
            if (i==NONE) {continue;}
            if (!bake_valid(i)) {continue;}
            let at=bitcast<u32>(bake_texels[i].normal.w);
            let delta=vec2<f32>(xy)-vec2<f32>(f32(at&65535u),f32(at>>16u));
            let weight=1.0/max(dot(delta,delta),0.25);
            for (var k=0u;k<4u;k++) {layers.l[k]+=weight*bake_irradiance(i,k);}
            sum+=weight;
        }
    }
    if (sum>0.0) {for (var k=0u;k<4u;k++) {layers.l[k]/=sum;}}
    else {layers=bake_resolved(d.z);}
    bake_store(d.x,xy,layers);
}
