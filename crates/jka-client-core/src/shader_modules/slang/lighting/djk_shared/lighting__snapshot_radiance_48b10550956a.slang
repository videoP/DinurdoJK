

[shader("compute")]
[numthreads(64, 1, 1)]
void snapshot_radiance(uint3 gid : SV_DispatchThreadID) {
if (gid.x >= min(frame.counts.x, counters[0].live_count)) { return; }
    let id = alive[gid.x];
    previous_sh[id] = surfels[id].radiance;
}


bool surfel_redundant(uint id, float3 p, float3 n, float radius) {
    let level=level_from_radius(radius);
    let thin_dist2=sq(radius*spacing(level)*0.75);
    let ci=cell_index(cell_of(p,level),level);
    let count=grid[ci].count;
    for(var i=0u;i<count;i++) {
        let other=cell_ids[grid[ci].offset+i];
        if (other>=id) { continue; }
        let og=load_geometry(other);
        let delta=p-og.position_radius.xyz;
        if (dot(delta,delta)<thin_dist2 && dot(n,normalize(og.normal.xyz))>0.5) { return true; }
    }
    return false;
}

// Life, unseen age and thinning; everything integration owes an idle surfel.
void advance_state(uint id, State state, Geometry g, float max_inconsistency) {
    let next_life=min(life(state)+1u,255u);
    let unseen=djk_select(min(recycle(state)+1u,255u),0u,(state.properties&(1u<<17u))!=0u);
    var redundant=false;
    if (next_life>1u) {
        redundant=surfel_redundant(id,g.position_radius.xyz,normalize(g.normal.xyz),g.position_radius.w);
    }
    var updated=state;
    updated.properties=next_life|(unseen<<8u)|(state.properties&(1u<<16u))|djk_select(0u,1u<<19u,redundant);
    updated.max_inconsistency=max_inconsistency;
    store_state(id,updated);
}


[shader("compute")]
[numthreads(4, 4, 1)]
void integrate(uint3 group : SV_GroupID, uint lane : SV_GroupIndex) {
let live_index=group.x+group.y*frame.counts.w;
    if (lane==0u) {
        uint limit=min(frame.counts.x,counters[0].live_count);
        if (live_index<limit) {
            let idle_id=alive[live_index];
            let idle=load_state(idle_id);
            // No new rays: the accumulated radiance is already stored.
            if (idle.ray_count==0u && life(idle)>0u) {
                advance_state(idle_id,idle,load_geometry(idle_id),idle.max_inconsistency);
                limit=0u;
            }
        }
        live_limit=limit;
    }
    GroupMemoryBarrierWithGroupSync();
    if (live_index>=live_limit) { return; }
    let id=alive[live_index];
    let g=load_geometry(id);
    let state=load_state(id);
    let age=life(state);
    let n=normalize(g.normal.xyz);
    let p=g.position_radius.xyz;
    let radius=g.position_radius.w;
    let d=texel_direction(n,lane);
    if (lane==0u) {
        seed_sh=sh_zero(); seed_weight=0.0; seed_max_lum=0.0;
        if (age==0u) {
            let level=level_from_radius(radius);
            for(var l=level-min(level,1u); l<=min(level+1u,7u); l++) {
                let ci=cell_index(cell_of(p,l),l);
                let count=grid[ci].count;
                for(var i=0u;i<count;i++) {
                    let other=cell_ids[grid[ci].offset+i];
                    if (other==id) { continue; }
                    let og=load_geometry(other);
                    let on=normalize(og.normal.xyz);
                    let dot_n=dot(n,on);
                    let delta=p-og.position_radius.xyz;
                    let dist2=dot(delta,delta);
                    if (dot_n<=0.0 || dist2>=sq(og.position_radius.w)) { continue; }
                    let w=geometry_weight(delta,on,og.position_radius.w,dist2,dot_n);
                    if (w<=0.0) { continue; }
                    let sh=unpack_sh(previous_sh[other]);
                    seed_sh=sh_add(seed_sh,sh_mul(sh,w));
                    seed_weight+=w;
                    seed_max_lum=max(seed_max_lum,dot(LUMA,max(float3(0),sh_evaluate(sh,n))));
                }
            }
            if (seed_weight>0.0) { seed_sh=sh_mul(seed_sh,1.0/seed_weight); }
        }
    }
    GroupMemoryBarrierWithGroupSync();
    var result=float3(0);
    var result_depth=float2(0);
    var total_weight=0.0;
    var depth_weight_sum=0.0;
    for(var r=0u;r<state.ray_count;r++) {
        let ray=rays[state.ray_offset+r];
        let direction_depth=ray_direction_depth(ray);
        let depth=moment_distance(djk_select(radius,clamp(direction_depth.w,0.0,radius),direction_depth.w>0.0));
        let w=sat(dot(d,direction_depth.xyz)+0.01);
        if (w>WEIGHT_EPSILON) { result+=unpack_r11g11b10(ray.z)*w; total_weight+=w; }
        let dw=pow(w,32.0);
        if (dw>WEIGHT_EPSILON) { result_depth+=float2(depth,sq(depth))*dw; depth_weight_sum+=dw; }
    }
    if (total_weight>WEIGHT_EPSILON) { result/=total_weight; }
    if (depth_weight_sum>WEIGHT_EPSILON) { result_depth/=depth_weight_sum; }
    let index=id*16u+lane;
    var v=unpack_variance(variance_data[index]);
    if (age==0u) {
        var seed=result;
        if (seed_weight>0.0) {
            seed=max(float3(0),sh_evaluate(seed_sh,d));
            let lum=dot(LUMA,seed);
            if (lum>seed_max_lum) { seed*=seed_max_lum/max(lum,1e-5); }
        }
        v=djk_make_Variance(float4(seed,0.0),float4(seed,1.0),float4(0));
    }
    let has_rays=total_weight>WEIGHT_EPSILON;
    if (has_rays || age==0u) {
        if (has_rays) { v=estimate(result,v,0.1); }
        variance_data[index]=pack_variance(v);
    }
    if (depth_weight_sum>WEIGHT_EPSILON || age==0u) {
        if (age==0u && depth_weight_sum<=WEIGHT_EPSILON) {
            let depth=moment_distance(radius);
            result_depth=float2(depth,sq(depth));
        } else if (age>0u) { result_depth=lerp(load_moment(id,lane),result_depth,0.02); }
        store_moment(id,lane,result_depth);
    }
    texels[lane]=v.mean_vbbr.xyz;
    inconsistencies[lane]=v.short_mean_inconsistency.w;
    AllMemoryBarrierWithGroupSync();
    GroupMemoryBarrierWithGroupSync();
    if (lane==0u) {
        var out_sh=sh_zero();
        var max_inc=0.0;
        for(var t=0u;t<16u;t++) {
            out_sh=sh_add(out_sh,sh_project(texel_direction(n,t),texels[t]));
            max_inc=max(max_inc,inconsistencies[t]);
        }
        surfels[id].radiance=pack_sh(sh_mul(out_sh,2.0*PI/16.0));
        advance_state(id,state,g,max_inc);
    }
}
