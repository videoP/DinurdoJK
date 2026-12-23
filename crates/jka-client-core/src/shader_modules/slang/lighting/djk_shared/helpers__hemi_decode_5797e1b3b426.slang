

float3 hemi_decode(float2 e) {
let t = float2(e.x+e.y,e.x-e.y)*0.5;
    return normalize(float3(t,1.0-abs(t.x)-abs(t.y)));
}


float3 texel_direction(float3 n, uint t) {
let xy = float2(float(t%4u),float(t/4u));
    return normalize(mul(hemi_decode((xy+0.5)*0.5-1.0), tangent_basis(n)));
}


SH sh_zero() {
return djk_make_SH(float4(0),float4(0),float4(0),float4(0));
}


SH sh_add(SH a, SH b) {
return djk_make_SH(a.c0+b.c0,a.c1+b.c1,a.c2+b.c2,a.c3+b.c3);
}


SH sh_mul(SH a, float w) {
return djk_make_SH(a.c0*w,a.c1*w,a.c2*w,a.c3*w);
}


SH sh_project(float3 d, float3 v) {
let c = float4(v,0);
    return djk_make_SH(c*BASIS_L0,c*(BASIS_L1*d.y),c*(BASIS_L1*d.z),c*(BASIS_L1*d.x));
}


float3 sh_evaluate(SH sh, float3 d) {
return sh.c0.xyz*BASIS_L0 + BASIS_L1*(sh.c1.xyz*d.y+sh.c2.xyz*d.z+sh.c3.xyz*d.x);
}


Variance estimate(float3 input_value, Variance data, float blend) {
var mean = data.mean_vbbr.xyz;
    var short_mean = data.short_mean_inconsistency.xyz;
    var variance = data.variance.xyz;
    var vbbr = data.mean_vbbr.w;
    var inconsistency = data.short_mean_inconsistency.w;
    let threshold = 0.1+short_mean+sqrt(max(float3(1e-5),variance))*8.0;
    let y = input_value-max(float3(0),input_value-threshold);
    let delta = y-short_mean;
    short_mean = lerp(short_mean,y,blend);
    variance = lerp(variance,delta*(y-short_mean),blend*0.5);
    let dev = sqrt(max(float3(1e-5),variance));
    let relative = dot(LUMA,abs(mean-short_mean)/max(float3(1e-5),dev));
    inconsistency = lerp(inconsistency,relative,0.08);
    let reduction = clamp(dot(LUMA,0.5*short_mean/max(float3(1e-5),dev)),1.0/32.0,1.0);
    let catchup = clamp(smoothstep(0.0,1.0,relative*max(0.02,inconsistency-0.2)),1.0/256.0,1.0)*vbbr;
    vbbr = lerp(vbbr,reduction,0.1);
    mean = lerp(mean,y,sat(catchup));
    return djk_make_Variance(float4(mean,vbbr),float4(short_mean,inconsistency),float4(variance,0));
}


[shader("compute")]
[numthreads(32, 1, 1)]
void count_grid(uint3 gid : SV_DispatchThreadID) {
if (gid.x>=min(frame.counts.x,counters[0].live_count)) { return; }
    let id = alive[gid.x];
    let g = load_geometry(id);
    if (g.position_radius.w<=0.0) { return; }
    let level = level_from_radius(g.position_radius.w);
    let center = cell_of(g.position_radius.xyz,level);
    for(var x=-1; x<=1; x++) { for(var y=-1; y<=1; y++) { for(var z=-1; z<=1; z++) {
        let c = center+int3(x,y,z);
        if (cell_intersects(g,c,level)) { InterlockedAdd(grid[cell_index(c,level)].count,1u); }
    } } }
}


[shader("compute")]
[numthreads(256, 1, 1)]
void grid_offsets(uint3 gid : SV_DispatchThreadID) {
if (gid.x>=TOTAL_CELLS) { return; }
    let count = grid[gid.x].count;
    if (count==0u) { return; }
    { uint djk_original = (uint)0; InterlockedAdd(counters[0].cell_allocator,count, djk_original); grid[gid.x].offset = djk_original; }
    grid[gid.x].count = 0u;
}


[shader("compute")]
[numthreads(32, 1, 1)]
void bin_grid(uint3 gid : SV_DispatchThreadID) {
if (gid.x>=min(frame.counts.x,counters[0].live_count)) { return; }
    let id=alive[gid.x];
    let g=load_geometry(id);
    if (g.position_radius.w<=0.0) { return; }
    let level=level_from_radius(g.position_radius.w);
    let center=cell_of(g.position_radius.xyz,level);
    for(var x=-1; x<=1; x++) { for(var y=-1; y<=1; y++) { for(var z=-1; z<=1; z++) {
        let c=center+int3(x,y,z);
        if (cell_intersects(g,c,level)) {
            let i=cell_index(c,level);
            uint offset = (uint)0; InterlockedAdd(grid[i].count,1u, offset);
            cell_ids[grid[i].offset+offset]=id;
        }
    } } }
}


[shader("compute")]
[numthreads(32, 1, 1)]
void schedule_rays(uint3 gid : SV_DispatchThreadID) {
if (gid.x>=min(frame.counts.x,counters[0].live_count)) { return; }
    let id=alive[gid.x];
    let g=load_geometry(id);
    var s=load_state(id);
    s.ray_offset=0u; s.ray_count=0u;
    if (g.position_radius.w>0.0) {
        let level=level_from_radius(g.position_radius.w);
        let boost=uint(lerp(64.0,8.0,float(level)/7.0));
        let continuous=continuous_level(g.position_radius.xyz);
        let period=uint(clamp(round(lerp(1.0,8.0,sat(continuous/7.0))*exp2(max(0.0,continuous-7.0))),1.0,32.0));
        let phase=uint(hash01(id)*float(period));
        
        
        var request=max(1u,uint(sat(s.max_inconsistency)*float(boost)));
        if (recycle(s)>10u) { request=1u; }
        if (recycle(s)>60u || ((frame.counts.y+phase)%period)!=0u) { request=0u; }
        if (request>0u) {
            uint offset = (uint)0; InterlockedAdd(counters[0].ray_count,request, offset);
            
            s.ray_offset=offset;
            if (offset<frame.counts.z) { s.ray_count=min(request,frame.counts.z-offset); }
            for(var r=0u;r<s.ray_count;r++) {
                rays[offset+r].w=id;
            }
        }
    }
    store_state(id,s);
}


[shader("compute")]
[numthreads(1, 1, 1)]
void prepare_trace_args() {
let n=min(counters[0].ray_count,frame.counts.z);
    trace_args[0]=(n+31u)/32u; trace_args[1]=1u; trace_args[2]=1u;
    // One integration workgroup per live surfel, wrapped at the dispatch width.
    let live=min(frame.counts.x,counters[0].live_count);
    trace_args[3]=min(live,frame.counts.w);
    trace_args[4]=(live+frame.counts.w-1u)/frame.counts.w;
    trace_args[5]=1u;
}
