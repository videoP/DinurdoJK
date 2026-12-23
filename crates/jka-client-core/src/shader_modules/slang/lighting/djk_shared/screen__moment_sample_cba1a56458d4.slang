

float2 moment_sample(uint id, float3 n, float3 direction) {
var hemi_local=normalize(mul(direction, transpose(tangent_basis(n))));
    hemi_local.z=sat(hemi_local.z);
    
    if (dot(hemi_local,hemi_local)==0.0) { hemi_local=float3(0,0,1); }
    let pixel=clamp((hemi_encode(hemi_local)*0.5+0.5)*4.0,float2(0.5),float2(3.5));
    return filter_moment(id,pixel);
}


float visibility_weight(uint id, float3 n, float3 delta, float dist) {
if (dist==0.0) { return 1.0; }
    return moment_weight(moment_sample(id,n,delta/dist),moment_distance(dist));
}


Gathered sample_cache_impl(float3 p, float3 n, bool feedback, bool mark_seen) {
let level=level_at(p);
    var sum=float3(0);
    var weight_sum=0.0;
    var coverage=0.0;
    var nearest=1e30;
    for(var l=level-min(level,1u); l<=min(level+1u,7u); l++) {
        let ci=cell_index(cell_of(p,l),l);
        let count=grid[ci].count;
        
        let iterations=count;
        for(var i=0u;i<iterations;i++) {
            let id=cell_ids[grid[ci].offset+i];
            let delta=p-surfels[id].position;
            let dist2=dot(delta,delta);
            let radius=unpack_radius(surfels[id].radius);
            if (dist2>=sq(radius)) { continue; }
            let gn=normalize(unpack_normal(surfels[id].normal));
            let dot_n=dot(n,gn);
            if (dot_n<=0.0) { continue; }
            let loose=sat(dot_n)*radial_weight(dist2,radius);
            var w=loose;
            if (!feedback) {
                let props=states[id].properties;
                if (mark_seen && (props&(1u<<17u))==0u) { InterlockedOr(states[id].properties,1u<<17u); }
                coverage+=loose;
                if (dot_n>0.5) { nearest=min(nearest,dist2); }
                w=geometry_weight(delta,gn,radius,dist2,dot_n)*sat(float(props&255u)/64.0);
            }
            if (w<=0.0) { continue; }
            w*=visibility_weight(id,gn,delta,sqrt(dist2));
            sum+=max(float3(0),sh_irradiance(unpack_sh(surfels[id].radiance),n))*w;
            weight_sum+=w;
        }
    }
    if (weight_sum>0.0) { sum*=djk_select(1.0,0.95,feedback)/(PI*weight_sum); }
    return djk_make_Gathered(float4(sum,weight_sum),float4(coverage,nearest,0,0));
}
