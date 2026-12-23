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
// [1].w counts rays that hit a back face; [2].w sums the squared flat samples.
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
// Neighbour receiver one texel away on the same surface (CPU mask, position.w
// bits 8+), or NONE. q3map2 filters each surface's own raw lightmap; atlas
// neighbours across a chart edge are unrelated surfaces.
fn bake_adjacent(i: u32, d: vec2<i32>) -> u32 {
    if (all(d == vec2<i32>(0))) { return i; }
    let at = bitcast<u32>(bake_texels[i].position.w);
    if (((at >> 8u) & (1u << u32((d.y + 1) * 3 + d.x + 1))) == 0u) { return NONE; }
    let packed = bitcast<u32>(bake_texels[i].normal.w);
    let p = vec2<i32>(i32(packed & 0xffffu), i32(packed >> 16u)) + d;
    if (any(p < vec2<i32>(0)) || any(p >= vec2<i32>(bake.page.xy))) { return NONE; }
    let j = bake_texel_index[((at & 0xffu) * bake.page.y + u32(p.y)) * bake.page.x + u32(p.x)];
    // Shared-surfel compaction may map this address to another receiver.
    if (j == NONE || bitcast<u32>(bake_texels[j].normal.w) != (u32(p.x) | (u32(p.y) << 16u))) { return NONE; }
    return j;
}
// Receiver at `offset`, reached by walking connected same-surface texels. A
// valid centre does not walk through buried texels, so light cannot cross a
// wall standing on the surface; a buried centre may walk out from under it.
fn bake_reach(i: u32, offset: vec2<i32>, through_invalid: bool) -> u32 {
    let steps = max(abs(offset.x), abs(offset.y));
    var at = i;
    var done = vec2<i32>(0);
    for (var s = 1; s <= steps; s++) {
        let next = vec2<i32>(round(vec2<f32>(offset) * (f32(s) / f32(steps))));
        at = bake_adjacent(at, next - done);
        if (at == NONE) { return NONE; }
        if (!through_invalid && !bake_valid(at)) { return NONE; }
        done = next;
    }
    return at;
}
// Variance of this texel's flat irradiance estimate, summed over rgb.
fn bake_variance(i: u32) -> f32 {
    let count = bake_accum[i * 4u].w;
    if (count <= 1.0) { return 0.0; }
    let mean = bake_accum[i * 4u].rgb / count;
    return max(bake_accum[i * 4u + 2u].w / count - dot(mean, mean), 0.0) * (39.47841760435743 / count);
}
// Filter weight: low when one lucky path makes up most of a texel's sum. A path
// ending beside a lamp can outweigh hundreds of others; averaging it into the
// surface only turns the bright texel into a soft glow. Let the neighbours
// that did not draw it decide. Fades out by itself as samples accumulate.
fn bake_trust(i: u32) -> f32 {
    let peak = bake_accum[i * 4u + 3u].w;
    let total = dot(bake_accum[i * 4u].rgb, vec3<f32>(1.0));
    let trust = clamp(0.1 * total / max(peak, 1e-20), 1e-3, 1.0);
    return trust;
}
// Every texel traces its own paths, so rare hits on small bright areas (the
// wall beside a light strip) leave neighbouring texels with visibly different
// colours. Average the texels of one surface whose difference is explained by
// their own sampling variance: the edge-stopping test of SVGF (Schied et al.
// 2017, 3x3 prefiltered variance) in a single 7x7 gather. Buried texels take
// the nearest valid texels of their surface.
const BAKE_FILTER_RADIUS: i32 = 3;
fn bake_resolved(i: u32) -> BakeLayers {
    var out: BakeLayers;
    let valid = bake_valid(i);
    let normal = bake_texels[i].normal.xyz;
    let centre = bake_irradiance(i, 0u);
    var variance = 0.0;
    if (valid) {
        var weight = 0.0;
        for (var dy = -1; dy <= 1; dy++) { for (var dx = -1; dx <= 1; dx++) {
            let j = bake_adjacent(i, vec2<i32>(dx, dy));
            if (j == NONE || !bake_valid(j)) { continue; }
            let w = f32((2 - abs(dx)) * (2 - abs(dy)));
            variance += w * bake_variance(j);
            weight += w;
        }}
        variance /= weight;
    }
    var sum = 0.0;
    for (var dy = -BAKE_FILTER_RADIUS; dy <= BAKE_FILTER_RADIUS; dy++) {
        for (var dx = -BAKE_FILTER_RADIUS; dx <= BAKE_FILTER_RADIUS; dx++) {
            let j = bake_reach(i, vec2<i32>(dx, dy), !valid);
            if (j == NONE || !bake_valid(j)) { continue; }
            // Spatial sigma 1.5 texels; normal exponent keeps curves shaped.
            let facing = max(dot(normal, bake_texels[j].normal.xyz), 0.0);
            var w = exp(-f32(dx * dx + dy * dy) / 4.5) * pow(facing, 16.0) * bake_trust(j);
            if (valid) {
                let delta = bake_irradiance(j, 0u) - centre;
                w *= exp(-dot(delta, delta) / (8.0 * (variance + bake_variance(j)) + 1e-12));
            }
            for (var k = 0u; k < 4u; k++) { out.l[k] += w * bake_irradiance(j, k); }
            sum += w;
        }
    }
    if (sum > 0.0) {
        for (var k = 0u; k < 4u; k++) { out.l[k] /= sum; }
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
            let anchor=bake_resolved(i);
            for (var k=0u;k<4u;k++) {layers.l[k]+=weight*anchor.l[k];}
            sum+=weight;
        }
    }
    if (sum>0.0) {for (var k=0u;k<4u;k++) {layers.l[k]/=sum;}}
    else {layers=bake_resolved(d.z);}
    bake_store(d.x,xy,layers);
}
