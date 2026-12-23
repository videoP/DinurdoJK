

// One lane per ray, two probes per workgroup.
groupshared float3 probe_radiance[32];
groupshared float3 probe_direction[32];
[shader("compute")]
[numthreads(32, 1, 1)]
void entity_probe_trace(uint3 group : SV_GroupID, uint lane : SV_GroupIndex) {
    let slot = group.x*2u+lane/16u;
    var i = 0u;
    var p = float4(0.0);
    if (slot < entity_probe_update.dims_count.w) { i = entity_probe_indices[slot]; p = entity_probe_points[i]; }
    if (p.w >= 0.5) {
        trace_cull_mask = 0x01u;
        let r = lane%16u;
        var shared_rng = rng_init(uint2(i, 0x4a3bu), frame.counts.y);
        let u = frac(rng_pair(shared_rng) + float(r+1u)*float2(0.7548776662466927,0.5698402909980532));
        var rng = rng_init(uint2(i, 0x4a3cu+r), frame.counts.y);
        let z = 1.0-2.0*u.x;
        let s = sqrt(max(0.0,1.0-z*z));
        let phi = 2.0*PI*u.y;
        let dir = float3(s*cos(phi),s*sin(phi),z);
        let hit = closest(p.xyz,dir,0.0001*camera.settings.z,camera.settings.x);
        var radiance = float3(0.0);
        if (hit.kind == 0u) {
            if ((camera.counts.y & 16u) != 0u) { radiance = sky_radiance(dir); }
        } else {
            let surface = load_static_surface(hit,dir);
            if (surface.valid && !surface.backface) { radiance = surfel_surface_radiance(surface,rng); }
        }
        probe_radiance[lane] = sanitize_radiance(max(radiance,float3(0.0)));
        probe_direction[lane] = dir;
    }
    GroupMemoryBarrierWithGroupSync();
    // Six lanes of each probe write one cube face each.
    let f = lane%16u;
    if (p.w < 0.5 || f >= 6u) { return; }
    let a = f/2u;
    var sum = float4(0.0);
    for (var r = lane-f; r < lane-f+16u; r++) {
        let c = probe_direction[r][a];
        if ((c<0.0) == (f%2u==1u)) { sum += float4(probe_radiance[r]*abs(c),abs(c)); }
    }
    if (sum.w <= 0.0) { return; }
    let dims = entity_probe_update.dims_count.xyz;
    let previous = entity_probe_history[i*6u+f];
    let count = min(previous.w+1.0,4.0);
    let value = lerp(previous.rgb,sum.rgb/sum.w,1.0/count);
    entity_probe_history[i*6u+f] = float4(value,count);
    textureStore(entity_probe_out,int3(int(i%dims.x),int((i/dims.x)%dims.y+(f%2u)*dims.y),int(i/(dims.x*dims.y)+a*dims.z)),float4(value,1.0));
}

[shader("compute")]
[numthreads(4, 4, 4)]
void entity_probe_clear(uint3 gid : SV_DispatchThreadID) {
if (all(gid < textureDimensions(entity_probe_out))) {
        textureStore(entity_probe_out,int3(gid),float4(0.0));
    }
}
