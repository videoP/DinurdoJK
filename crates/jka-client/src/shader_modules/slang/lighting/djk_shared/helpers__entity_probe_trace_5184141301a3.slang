

[shader("compute")]
[numthreads(32, 1, 1)]
void entity_probe_trace(uint3 gid : SV_DispatchThreadID) {
if (gid.x >= entity_probe_update.dims_count.w) { return; }
    let i = entity_probe_indices[gid.x];
    let p = entity_probe_points[i];
    if (p.w < 0.5) { return; }
    
    trace_cull_mask = 0x01u;
    float4 sums[6] = {};
    var rng = rng_init(uint2(i, 0x4a3bu), frame.counts.y);
    let offset = rng_pair(rng);
    
    
    for (var r = 0u; r < 16u; r++) {
        let u = frac(offset + float(r+1u)*float2(0.7548776662466927,0.5698402909980532));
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
            if (surface.valid && !surface.backface) {
                radiance = surfel_surface_radiance(surface,rng);
            }
        }
        radiance = sanitize_radiance(max(radiance,float3(0.0)));
        for (var a = 0u; a < 3u; a++) {
            let c = dir[a];
            let f = 2u*a+djk_select(0u,1u,c<0.0);
            sums[f] += float4(radiance*abs(c),abs(c));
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
            if (sum.w <= 0.0) { continue; }
            let previous = entity_probe_history[i*6u+f];
            
            
            let count = min(previous.w+1.0,4.0);
            let value = lerp(previous.rgb,sum.rgb/sum.w,1.0/count);
            entity_probe_history[i*6u+f] = float4(value,count);
            textureStore(entity_probe_out,int3(int(x),int(y+n*dims.y),int(z+a*dims.z)),float4(value,1.0));
        }
    }
}


[shader("compute")]
[numthreads(4, 4, 4)]
void entity_probe_clear(uint3 gid : SV_DispatchThreadID) {
if (all(gid < textureDimensions(entity_probe_out))) {
        textureStore(entity_probe_out,int3(gid),float4(0.0));
    }
}
