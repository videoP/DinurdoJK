// Source RNM's full-sphere ambient-cube estimator (rnm_bake.wgsl), fed by
// the same hit/material/light/cache functions as trace_surfel_rays. No rays
// start at model fragments; this is a bounded shared receiver update.
struct EntityProbeUpdate { dims_count: vec4<u32> }
@group(1) @binding(23) var<storage,read> entity_probe_points: array<vec4<f32>>;
@group(1) @binding(24) var<storage,read> entity_probe_indices: array<u32>;
@group(1) @binding(25) var<uniform> entity_probe_update: EntityProbeUpdate;
@group(1) @binding(26) var<storage,read_write> entity_probe_history: array<vec4<f32>>;
@group(1) @binding(27) var entity_probe_out: texture_storage_3d<rgba16float,write>;

@compute @workgroup_size(32)
fn entity_probe_trace(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x >= entity_probe_update.dims_count.w { return; }
    let i = entity_probe_indices[gid.x];
    let p = entity_probe_points[i];
    if p.w < 0.5 { return; }
    // Like RNM, keep the receiving actor out of its own environment probe.
    trace_cull_mask = 0x01u;
    var sums: array<vec4<f32>,6>;
    var rng = rng_init(vec2<u32>(i, 0x4a3bu), frame.counts.y);
    let offset = rng_pair(&rng);
    // Match the RNM bake's cosine-weighted spherical integration, using a
    // rotated low-discrepancy sequence. 16 rays / probe / scheduled update.
    for (var r = 0u; r < 16u; r++) {
        let u = fract(offset + f32(r+1u)*vec2<f32>(0.7548776662466927,0.5698402909980532));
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
            if surface.valid && !surface.backface {
                radiance = surfel_surface_radiance(surface,&rng);
            }
        }
        radiance = sanitize_radiance(max(radiance,vec3<f32>(0.0)));
        for (var a = 0u; a < 3u; a++) {
            let c = dir[a];
            let f = 2u*a+select(0u,1u,c<0.0);
            sums[f] += vec4<f32>(radiance*abs(c),abs(c));
        }
    }
    let dims = entity_probe_update.dims_count.xyz;
    let x = i%dims.x;
    let y = (i/dims.x)%dims.y;
    let z = i/(dims.x*dims.y);
    for (var a = 0u; a < 3u; a++) {
        for (var n = 0u; n < 2u; n++) {
            let f = a*2u+n;
            let sum = sums[f];
            if sum.w <= 0.0 { continue; }
            let previous = entity_probe_history[i*6u+f];
            // Four-update moving history: bounded lag for moving FX, stable
            // mean for stationary light. The stored RGB is E/pi, like RNM.
            let count = min(previous.w+1.0,4.0);
            let value = mix(previous.rgb,sum.rgb/sum.w,1.0/count);
            entity_probe_history[i*6u+f] = vec4<f32>(value,count);
            textureStore(entity_probe_out,vec3<i32>(i32(x),i32(y+n*dims.y),i32(z+a*dims.z)),vec4<f32>(value,1.0));
        }
    }
}

@compute @workgroup_size(4,4,4)
fn entity_probe_clear(@builtin(global_invocation_id) gid: vec3<u32>) {
    if all(gid < textureDimensions(entity_probe_out)) {
        textureStore(entity_probe_out,vec3<i32>(gid),vec4<f32>(0.0));
    }
}
