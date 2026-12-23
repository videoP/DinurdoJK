// Source RNM's full-sphere ambient-cube estimator (rnm_bake.wgsl), fed by
// the same hit/material/light/cache functions as trace_surfel_rays. No rays
// start at model fragments; this is a bounded shared receiver update.
struct EntityProbeUpdate { dims_count: vec4<u32> }
@group(1) @binding(23) var<storage,read> entity_probe_points: array<vec4<f32>>;
@group(1) @binding(24) var<storage,read> entity_probe_indices: array<u32>;
@group(1) @binding(25) var<uniform> entity_probe_update: EntityProbeUpdate;
@group(1) @binding(26) var<storage,read_write> entity_probe_history: array<vec4<f32>>;
@group(1) @binding(27) var entity_probe_out: texture_storage_3d<rgba16float,write>;

// One lane per ray, two probes per workgroup.
var<workgroup> probe_radiance: array<vec3<f32>,32>;
var<workgroup> probe_direction: array<vec3<f32>,32>;
@compute @workgroup_size(32)
fn entity_probe_trace(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let slot = group.x*2u+lane/16u;
    var i = 0u;
    var p = vec4<f32>(0.0);
    if slot < entity_probe_update.dims_count.w { i = entity_probe_indices[slot]; p = entity_probe_points[i]; }
    if p.w >= 0.5 {
        // Like RNM, keep the receiving actor out of its own environment probe.
        trace_cull_mask = 0x01u;
        let r = lane%16u;
        var shared_rng = rng_init(vec2<u32>(i, 0x4a3bu), frame.counts.y);
        // Match the RNM bake's cosine-weighted spherical integration, using a
        // rotated low-discrepancy sequence. 16 rays / probe / scheduled update.
        let u = fract(rng_pair(&shared_rng) + f32(r+1u)*vec2<f32>(0.7548776662466927,0.5698402909980532));
        var rng = rng_init(vec2<u32>(i, 0x4a3cu+r), frame.counts.y);
        let z = 1.0-2.0*u.x;
        let s = sqrt(max(0.0,1.0-z*z));
        let phi = 2.0*PI*u.y;
        let dir = vec3<f32>(s*cos(phi),s*sin(phi),z);
        // Probe illumination comes from the static environment; the regular
        // model direct-shadow and AO paths handle moving-object occlusion.
        let hit = closest(p.xyz,dir,0.0001*camera.settings.z,camera.settings.x);
        var radiance = vec3<f32>(0.0);
        if hit.kind == 0u {
            if (camera.counts.y & 16u) != 0u { radiance = sky_radiance(dir); }
        } else {
            let surface = load_static_surface(hit,dir);
            if surface.valid && !surface.backface { radiance = surfel_surface_radiance(surface,&rng); }
        }
        probe_radiance[lane] = sanitize_radiance(max(radiance,vec3<f32>(0.0)));
        probe_direction[lane] = dir;
    }
    workgroupBarrier();
    // Six lanes of each probe write one cube face each.
    let f = lane%16u;
    if p.w < 0.5 || f >= 6u { return; }
    let a = f/2u;
    var sum = vec4<f32>(0.0);
    for (var r = lane-f; r < lane-f+16u; r++) {
        let c = probe_direction[r][a];
        if (c<0.0) == (f%2u==1u) { sum += vec4<f32>(probe_radiance[r]*abs(c),abs(c)); }
    }
    if sum.w <= 0.0 { return; }
    let dims = entity_probe_update.dims_count.xyz;
    let previous = entity_probe_history[i*6u+f];
    // Four-update moving history: bounded lag for moving FX, stable
    // mean for stationary light. The stored RGB is E/pi, like RNM.
    let count = min(previous.w+1.0,4.0);
    let value = mix(previous.rgb,sum.rgb/sum.w,1.0/count);
    entity_probe_history[i*6u+f] = vec4<f32>(value,count);
    textureStore(entity_probe_out,vec3<i32>(i32(i%dims.x),i32((i/dims.x)%dims.y+(f%2u)*dims.y),i32(i/(dims.x*dims.y)+a*dims.z)),vec4<f32>(value,1.0));
}

@compute @workgroup_size(4,4,4)
fn entity_probe_clear(@builtin(global_invocation_id) gid: vec3<u32>) {
    if all(gid < textureDimensions(entity_probe_out)) {
        textureStore(entity_probe_out,vec3<i32>(gid),vec4<f32>(0.0));
    }
}
