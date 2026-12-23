// Lightmap-space GI bake with Source radiosity normal mapping (rnm_bake.rs).
// Concatenated after trace.wgsl, emitters.wgsl and the rt_core alpha helpers;
// hit radiance comes from trace.wgsl shade() with the RC source flags.
//
// Reference: Source vrad. Per lightmap sample it stores the flat irradiance
// and, for each of the three bump basis vectors b_i (common_fxc.h bumpBasis,
// built around the smooth normal by GetBumpNormals), the incoming light
// weighted by max(dot(direction, b_i), 0) over the hemisphere above the
// surface (vrad.cpp GatherLight: bumpSum[i] += v * dot(delta, normals[i])).
// vrad gathers that from radiosity patch transfers; here the integral is
// estimated by mixed uniform/cosine receiver sampling and independent diffuse
// path continuation with explicit analytic light-source evaluation.
// Deviation: the basis is rotated about the normal by rnm_frame(), a frame
// the world shader rebuilds from the interpolated normal, not by the face's
// texture S/T vectors. Source needs S/T because its shader works in tangent
// space; any rotation of the basis about the normal spans the same lobes.

struct BakeParams {
    counts: vec4<u32>, // texel count, window start (packed: work range count), window count, rays per texel
    page: vec4<u32>, // width, height, pages, tick
    settings: vec4<f32>, // x normal bias, y trace distance
    packed: vec4<u32>, // tile columns, padded page stride xy, transport solution slot
    borders: vec4<u32>, // start, count of borders owned by this window
};
// position.w: page | same-surface 3x3 neighbour mask << 8 (bit (dy+1)*3+(dx+1));
// normal.w: x | y << 16.
struct BakeTexel { position: vec4<f32>, normal: vec4<f32> };
@group(1) @binding(0) var<uniform> bake: BakeParams;
@group(1) @binding(1) var<storage, read> bake_texels: array<BakeTexel>;
// Per texel: [0] flat rgb sum with ray count in w, [1..3] basis rgb sums;
// [1].w counts rays that hit a back face; [2].w sums the squared flat samples;
// [3].w keeps the largest flat sample.
@group(1) @binding(2) var<storage, read_write> bake_accum: array<vec4<f32>>;
// pages * width * height: covered texel index, or the nearest covered texel
// for chart borders, else NONE.
@group(1) @binding(4) var<storage, read> bake_texel_index: array<u32>;
@group(1) @binding(5) var<storage, read> bake_pages: array<u32>;
@group(1) @binding(6) var bake_output: texture_storage_2d_array<rgba16float, write>;
// Chart border texels: x page, y x | y << 16, z source texel.
@group(1) @binding(7) var<storage, read> bake_dilate: array<vec4<u32>>;
// Packed bake work: up to 2048 contiguous receiver ranges, two per vec4, each
// (first receiver, exclusive end of the running thread count). A uniform
// avoids another storage slot; bake.counts.y holds the range count.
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


const RNM_BASIS = array<vec3<f32>, 3>(
    vec3<f32>(0.81649661064147949, 0.0, 0.57735025882720947),
    vec3<f32>(-0.40824833512306213, 0.70710676908493042, 0.57735025882720947),
    vec3<f32>(-0.40824821591377258, -0.7071068286895752, 0.57735025882720947),
);
// Same frame as bsp.wgsl rnm_frame.
fn rnm_frame(n: vec3<f32>) -> mat3x3<f32> {
    let reference = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.z) > 0.9);
    let t = normalize(cross(reference, n));
    return mat3x3<f32>(t, cross(n, t), n);
}

// trace.wgsl reflected() hook. The bake always traces explicit paths
// (bake_explicit_path), so multi-bounce comes from the paths or the transport
// solution, never from a cache lookup here.
fn secondary_irradiance(position: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }

fn bake_hash(v: u32) -> u32 {
    var x = v * 747796405u + 2891336453u;
    x = ((x >> ((x >> 28u) + 4u)) ^ x) * 277803737u;
    return (x >> 22u) ^ x;
}
// Set by bake_cast: the ray hit the back of static BSP geometry.
var<private> bake_backface: bool;
// Same orientation test as trace.wgsl shade() (interpolated vertex normal).
fn bake_hit_backface(hit: RayIntersection, dir: vec3<f32>) -> bool {
    if (hit.instance_custom_data != STATIC_OPAQUE_ID || hit.geometry_index >= scene[0u]) { return false; }
    let g = scene[1u] + hit.geometry_index * 2u;
    if (hit.primitive_index >= scene[g + 1u]) { return false; }
    let t = scene[2u] + (scene[g] + hit.primitive_index) * 4u;
    let bary = vec3<f32>(1.0 - hit.barycentrics.x - hit.barycentrics.y, hit.barycentrics);
    let n = v3(scene[t] * 15u + 7u) * bary.x + v3(scene[t + 1u] * 15u + 7u) * bary.y + v3(scene[t + 2u] * 15u + 7u) * bary.z;
    return dot(n, dir) > 0.0;
}
// Trace an independent diffuse path from the receiver. Evaluate every fixed
// lamp and celestial source explicitly at each surface hit (next-event
// estimation for the engine's analytic lamp proxies). Cosine-sampled
// continuation cancels the Lambertian cosine/pdf, leaving albedo throughput.
// No dependence on previous lightmap iterations or receiver atlas coverage.
fn bake_cast(origin: vec3<f32>, dir: vec3<f32>, seed: u32) -> vec3<f32> {
    bake_backface = false;
    bake_explicit_path = true;
    var o = origin;
    var d = dir;
    var throughput = vec3<f32>(1.0);
    var result = vec3<f32>(0.0);
    var rng = seed;
    let depth = u32(clamp(camera.settings.w, 1.0, 16.0));
    for (var bounce = 0u; bounce <= depth; bounce++) {
        let hit = closest(o,d,0.0,bake.settings.y);
        if (hit.kind == 0u) {
            // A primary miss is direct sky, supplied by world lighting.
            // An escaped continuation is indirect sky and belongs here.
            if (bounce > 0u && (camera.counts.w & SKY) != 0u) {
                result += throughput * sky_radiance(d);
            }
            break;
        }
        if (bounce == depth) { break; }
        if (bounce == 0u) { bake_backface = bake_hit_backface(hit,d); }
        path_hit_valid = false;
        map_lamp_seed = bake_hash(rng ^ (bounce*0x9e3779b9u) ^ 0x51ed270bu);
        var local = shade(hit,o,d);
        if (bounce==0u && bake.packed.w!=0u && path_hit_valid && (camera.counts.w & LOCAL_BOUNCE)==0u) {
            // Highlights beside a lamp are small and very bright, so few paths
            // find them. Take light up to the patch's limit exactly and the
            // rest as the patch average (transport_inject): same energy.
            let node=transport_hit_node(hit);
            if (node!=NONE && transport_solution[node].w>0.0) {
                let split=transport_solution[4u*transport_meta[0].y+node];
                local=min(local,path_albedo*split.w)+path_albedo*split.rgb;
            }
        }
        result += throughput * local;
        if (!path_hit_valid) { break; }
        // The graph stores incident irradiance / pi, not outgoing radiance.
        // Retain exact primary-hit source evaluation, then add only the
        // cached sky/secondary contribution (no double-counted direct light).
        if (bounce==0u && bake.packed.w!=0u) {
            let node=transport_lookup_node(hit,rng);
            let nodes=transport_meta[0].y;
            // A buried patch has no solution: continue the explicit path.
            if (node!=NONE && transport_solution[node].w>0.0) {
                let indirect=max(transport_solution[bake.packed.w*nodes+node].rgb-transport_solution[node].rgb,vec3<f32>(0.0));
                return result+path_albedo*indirect;
            }
        }
        throughput *= path_albedo;
        if (all(throughput <= vec3<f32>(0.0))) { break; }
        rng = bake_hash(rng);
        let u = f32(rng >> 8u) * (1.0 / 16777216.0);
        rng = bake_hash(rng);
        let v = f32(rng >> 8u) * (1.0 / 16777216.0);
        let n = path_normal;
        let ref_axis = select(vec3<f32>(0,0,1),vec3<f32>(1,0,0),abs(n.z)>0.9);
        let tx = normalize(cross(ref_axis,n));
        let ty = cross(n,tx);
        let phi = 2.0*PI*v;
        d = sqrt(u)*(cos(phi)*tx+sin(phi)*ty)+sqrt(1.0-u)*n;
        if (dot(d,path_geometric_normal)<=0.0) { break; }
        o = path_position + path_geometric_normal * bake.settings.x;
    }
    return result;
}

@compute @workgroup_size(64)
fn bake_trace_packed(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>) {
    let w = id.x + id.y * nwg.x * 64u;
    if (w >= bake.counts.z) { return; }
    bake_trace_receiver(bake_work_index(w));
}
fn bake_trace_receiver(i: u32) {
    let texel = bake_texels[i];
    let n = normalize(texel.normal.xyz);
    let frame = rnm_frame(n);
    let basis = mat3x3<f32>(frame * RNM_BASIS[0], frame * RNM_BASIS[1], frame * RNM_BASIS[2]);
    let origin = texel.position.xyz + n * bake.settings.x;
    // Static world only (q3map2 bakes no entity occluders by default).
    trace_cull_mask = 0x01u;
    var flat_sum = bake_accum[i * 4u];
    var sum1 = bake_accum[i * 4u + 1u];
    var sum2 = bake_accum[i * 4u + 2u];
    var sum3 = bake_accum[i * 4u + 3u];
    // R2 sequence over this texel's sample index, offset per texel.
    // The seed belongs to the receiver, not its camera-prioritized index.
    let xy = bitcast<u32>(texel.normal.w);
    let pixel = (bitcast<u32>(texel.position.w) & 255u) * bake.page.x * bake.page.y
        + (xy >> 16u) * bake.page.x + (xy & 65535u);
    let offset = vec2<f32>(f32(bake_hash(pixel * 2u + 1u)), f32(bake_hash(pixel * 2u + 2u))) * (1.0 / 4294967296.0);
    let first = u32(flat_sum.w);
    for (var r = 0u; r < bake.counts.w; r++) {
        let k = f32(first + r + 1u);
        let u = fract(offset + k * vec2<f32>(0.7548776662466927, 0.5698402909980532));
        // Equal mixture of uniform and cosine-weighted hemispheres. The
        // uniform component bounds RNM lobe weights at grazing angles.
        let z = select(2.0*u.x,sqrt(max(2.0*u.x-1.0,0.0)),u.x>=0.5);
        let s = sqrt(max(1.0 - z * z, 0.0));
        let phi = 6.283185307179586 * u.y;
        let dir = frame * vec3<f32>(s * cos(phi), s * sin(phi), z);
        let l = bake_cast(origin, dir, bake_hash(pixel ^ ((first+r+1u)*0x9e3779b9u))) / (0.5+z);
        flat_sum += vec4<f32>(l*z, 1.0);
        sum1 += vec4<f32>(l*max(dot(dir,basis[0]),0.0), select(0.0, 1.0, bake_backface));
        sum2 += vec4<f32>(l*max(dot(dir,basis[1]),0.0), dot(l,l)*z*z);
        sum3 = vec4<f32>(sum3.rgb + l*max(dot(dir,basis[2]),0.0), max(sum3.w, dot(l,vec3<f32>(1.0))*z));
    }
    bake_accum[i * 4u] = flat_sum;
    bake_accum[i * 4u + 1u] = sum1;
    bake_accum[i * 4u + 2u] = sum2;
    bake_accum[i * 4u + 3u] = sum3;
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
@compute @workgroup_size(64)
fn bake_resolve(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>) {
    let w = id.x + id.y * nwg.x * 64u;
    if (w >= bake.counts.z) { return; }
    bake_resolve_receiver((bake.counts.y + w) % bake.counts.x);
}
@compute @workgroup_size(64)
fn bake_resolve_packed(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>) {
    let w = id.x + id.y * nwg.x * 64u;
    if (w >= bake.counts.z) { return; }
    bake_resolve_receiver(bake_work_index(w));
}
fn bake_resolve_receiver(i: u32) {
    let texel = bake_texels[i];
    let layers = bake_resolved(i);
    let packed = bitcast<u32>(texel.normal.w);
    bake_store(bitcast<u32>(texel.position.w) & 0xffu, vec2<u32>(packed & 0xffffu, packed >> 16u), layers);
}
@compute @workgroup_size(64)
fn bake_fill_borders(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>) {
    let w = id.x + id.y * nwg.x * 64u;
    if (w >= bake.borders.y) { return; }
    bake_fill_border(bake.borders.x+w);
}
@compute @workgroup_size(64)
fn bake_fill_borders_packed(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>) {
    let w = id.x + id.y * nwg.x * 64u;
    if (w >= bake.borders.y) { return; }
    bake_fill_border(bake_work_index(w));
}
fn bake_fill_border(i: u32) {
    let d = bake_dilate[i];
    bake_store(d.x, vec2<u32>(d.y & 0xffffu, d.y >> 16u), bake_resolved(d.z));
}

// Model probe volume (Source vrad leaf_ambient_lighting.cpp
// ComputeAmbientFromSphericalSamples): rays over the full sphere from each
// lightgrid probe; each ambient-cube face j keeps sum(L * c) / sum(c) over the
// rays with c = dot(dir, axis_j) > 0, i.e. the cosine-weighted mean radiance
// of that hemisphere. That is E / pi, the multiplier the world shader applies
// to albedo for this bake, so models and world share one scale. Source adds
// emit_surface lights analytically (AddEmitSurfaceLights); here BSP emitters
// are found by the same rays (EMISSION hits). Faces are the renderer's axes
// (+X -X +Y -Y +Z -Z), packed as the Bevy atlas: x, y + negative * by,
// z + axis * bz. Like the world bake, this is indirect light only: models add
// it to their authored lightgrid lighting, as BSP surfaces add the world bake
// to their lightmap (Source likewise adds direct world lights at runtime).
@group(1) @binding(8) var<storage, read> probe_points: array<vec4<f32>>;
@group(1) @binding(9) var<storage, read_write> probe_accum: array<vec4<f32>>;
@group(1) @binding(10) var probe_output: texture_storage_3d<rgba16float, write>;

@compute @workgroup_size(64)
fn probe_trace(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>) {
    let w = id.x + id.y * nwg.x * 64u;
    if (w >= bake.counts.z) { return; }
    let i = (bake.counts.y + w) % bake.counts.x;
    trace_cull_mask = 0x01u;
    let bx = bitcast<u32>(bake.settings.z);
    let by = bitcast<u32>(bake.settings.w);
    let bz = bake.counts.x / max(bx * by, 1u);
    let probe = probe_points[i];
    var sums: array<vec4<f32>, 6>;
    for (var f = 0u; f < 6u; f++) { sums[f] = probe_accum[i * 6u + f]; }
    if (probe.w > 0.5) {
        let offset = vec2<f32>(f32(bake_hash(i * 2u + 1u)), f32(bake_hash(i * 2u + 2u))) * (1.0 / 4294967296.0);
        for (var r = 0u; r < bake.counts.w; r++) {
            let k = f32(bake.page.w * bake.counts.w + r + 1u);
            let u = fract(offset + k * vec2<f32>(0.7548776662466927, 0.5698402909980532));
            // Uniform sphere: z = cos(theta) uniform in [-1, 1].
            let z = 1.0 - 2.0 * u.x;
            let s = sqrt(max(1.0 - z * z, 0.0));
            let phi = 6.283185307179586 * u.y;
            let dir = vec3<f32>(s * cos(phi), s * sin(phi), z);
            let l = bake_cast(probe.xyz, dir, bake_hash(i ^ ((bake.page.w*bake.counts.w+r+1u)*0x9e3779b9u)));
            for (var a = 0u; a < 3u; a++) {
                let c = dir[a];
                let f = a * 2u + select(0u, 1u, c < 0.0);
                sums[f] += vec4<f32>(l * abs(c), abs(c));
            }
        }
    }
    let x = i % bx;
    let y = (i / bx) % by;
    let zc = i / max(bx * by, 1u);
    for (var a = 0u; a < 3u; a++) {
        for (var n = 0u; n < 2u; n++) {
            let f = a * 2u + n;
            probe_accum[i * 6u + f] = sums[f];
            // Alpha = face validity: models add this as indirect light
            // (model_indirect_probe_light divides rgb by alpha).
            let valid = sums[f].w > 0.0;
            let v = select(vec3<f32>(0.0), sums[f].rgb / sums[f].w, valid);
            textureStore(probe_output, vec3<i32>(i32(x), i32(y + n * by), i32(zc + a * bz)), vec4<f32>(min(v, vec3<f32>(65504.0)), select(0.0, 1.0, valid)));
        }
    }
}

// Final statistics only: one invocation scans a compact 256-texel block.
// x primary paths, z/w min/max paths per receiver.
@group(1) @binding(15) var<storage, read_write> bake_statistics: array<vec4<u32>>;
@compute @workgroup_size(64)
fn bake_stats(@builtin(global_invocation_id) id:vec3<u32>, @builtin(num_workgroups) nwg:vec3<u32>) {
    let block=id.x+id.y*nwg.x*64u;
    if (block>=arrayLength(&bake_statistics)) {return;}
    let start=block*256u;
    let end=min(start+256u,bake.counts.x);
    var rays=0u;var max_samples=0u;var min_samples=0xffffffffu;
    for (var i=start;i<end;i++) {
        let n=u32(bake_accum[4u*i].w);
        rays+=n;max_samples=max(max_samples,n);min_samples=min(min_samples,n);
    }
    bake_statistics[block]=vec4<u32>(rays,0u,min_samples,max_samples);
}
