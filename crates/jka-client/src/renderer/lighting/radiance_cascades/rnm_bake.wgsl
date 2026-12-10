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
    counts: vec4<u32>, // texel count, window start, window count, rays per texel
    page: vec4<u32>, // width, height, pages, tick
    settings: vec4<f32>, // x normal bias, y trace distance
    packed: vec4<u32>, // columns (zero for legacy array), padded page stride xy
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
// Per texel resolved flat irradiance (w = 1 once sampled), read at hits.
@group(1) @binding(3) var<storage, read_write> bake_flat: array<vec4<f32>>;
// pages * width * height: covered texel index, or the nearest covered texel
// for chart borders, else NONE.
@group(1) @binding(4) var<storage, read> bake_texel_index: array<u32>;
@group(1) @binding(5) var<storage, read> bake_pages: array<u32>;
@group(1) @binding(6) var bake_output: texture_storage_2d_array<rgba16float, write>;
// Chart border texels: x page, y x | y << 16, z source texel.
@group(1) @binding(7) var<storage, read> bake_dilate: array<vec4<u32>>;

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

// Multi-bounce: the bake's own flat irradiance at the hit's lightmap texel.
fn secondary_irradiance(position: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if (hit_triangle == NONE || hit_triangle >= arrayLength(&bake_pages)) { return vec3<f32>(0.0); }
    let page = bake_pages[hit_triangle];
    if (page >= bake.page.z) { return vec3<f32>(0.0); }
    let size = vec2<f32>(bake.page.xy);
    // q3map2 light_bounce.cpp RadSample reads the surface's own raw lightmap,
    // clamping to it (std::clamp(int(lightmap / superSample), 0, lm->w - 1)).
    // The BSP atlas has no gutters, so a hit near a chart edge would otherwise
    // read the next chart's luxel (bright seam lines). Clamp to the luxels
    // whose centres lie in the hit triangle's lightmap UV box: q3map2 blocks
    // are rectangles containing the whole surface, so these are its own.
    var lo = ceil(hit_lightmap_lo * size - 0.5);
    var hi = floor(hit_lightmap_hi * size - 0.5);
    let thin = floor(0.5 * (hit_lightmap_lo + hit_lightmap_hi) * size);
    lo = select(lo, thin, lo > hi);
    hi = max(hi, lo);
    let luxel = clamp(floor(hit_lightmap_uv * size), lo, hi);
    let xy = vec2<u32>(clamp(vec2<i32>(luxel), vec2<i32>(0), vec2<i32>(bake.page.xy) - 1));
    let texel = bake_texel_index[(page * bake.page.y + xy.y) * bake.page.x + xy.x];
    if (texel == NONE) { return vec3<f32>(0.0); }
    let e = bake_flat[texel];
    return select(vec3<f32>(0.0), max(e.rgb, vec3<f32>(0.0)), e.w > 0.0);
}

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
        let local = shade(hit,o,d);
        result += throughput * local;
        if (!path_hit_valid) { break; }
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
fn bake_trace(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>) {
    let w = id.x + id.y * nwg.x * 64u;
    if (w >= bake.counts.z) { return; }
    let i = (bake.counts.y + w) % bake.counts.x;
    let texel = bake_texels[i];
    let n = normalize(texel.normal.xyz);
    let frame = rnm_frame(n);
    let basis = mat3x3<f32>(frame * RNM_BASIS[0], frame * RNM_BASIS[1], frame * RNM_BASIS[2]);
    let origin = texel.position.xyz + n * bake.settings.x;
    // Static world only (q3map2 bakes no entity occluders by default).
    trace_cull_mask = 0x01u;
    var flat_sum = bake_accum[i * 4u];
    var sum1 = bake_accum[i * 4u + 1u];
    var sum2 = bake_accum[i * 4u + 2u].rgb;
    var sum3 = bake_accum[i * 4u + 3u].rgb;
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
        flat_sum += vec4<f32>(l * z, 1.0);
        sum1 += vec4<f32>(l * max(dot(dir, basis[0]), 0.0), select(0.0, 1.0, bake_backface));
        sum2 += l * max(dot(dir, basis[1]), 0.0);
        sum3 += l * max(dot(dir, basis[2]), 0.0);
    }
    bake_accum[i * 4u] = flat_sum;
    bake_accum[i * 4u + 1u] = sum1;
    bake_accum[i * 4u + 2u] = vec4<f32>(sum2, 0.0);
    bake_accum[i * 4u + 3u] = vec4<f32>(sum3, 0.0);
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
        if (bake.packed.x!=0u) {
            let tile=vec2<u32>(slot%bake.packed.x,slot/bake.packed.x)*bake.packed.yz;
            textureStore(bake_output,vec2<i32>(tile+xy),0,value);
        } else {
            textureStore(bake_output,vec2<i32>(xy),i32(slot),value);
        }
    }
}
@compute @workgroup_size(64)
fn bake_resolve(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>) {
    let w = id.x + id.y * nwg.x * 64u;
    if (w >= bake.counts.z) { return; }
    let i = (bake.counts.y + w) % bake.counts.x;
    let texel = bake_texels[i];
    let layers = bake_resolved(i);
    bake_flat[i] = vec4<f32>(layers.l[0], 1.0);
    let packed = bitcast<u32>(texel.normal.w);
    bake_store(bitcast<u32>(texel.position.w) & 0xffu, vec2<u32>(packed & 0xffffu, packed >> 16u), layers);
}
@compute @workgroup_size(64)
fn bake_fill_borders(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) nwg: vec3<u32>) {
    let w = id.x + id.y * nwg.x * 64u;
    if (w >= bake.borders.y) { return; }
    let d = bake_dilate[bake.borders.x+w];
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
// z + axis * bz.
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
            let v = select(vec3<f32>(0.0), sums[f].rgb / sums[f].w, sums[f].w > 0.0);
            textureStore(probe_output, vec3<i32>(i32(x), i32(y + n * by), i32(zc + a * bz)), vec4<f32>(min(v, vec3<f32>(65504.0)), 0.0));
        }
    }
}
