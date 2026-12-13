

[shader("compute")]
[numthreads(32, 1, 1)]
void trace_surfel_rays(uint3 gid : SV_DispatchThreadID) {
let slot=gid.x;
    if (slot>=min(counters[0].ray_count,frame.counts.z)) { return; }
    let id=rays[slot].w;
    let n=normalize(unpack_normal(surfels[id].normal));
    var rng=rng_init(uint2(slot),frame.counts.y);
    
    
    
    let discarded0=rng_pair(rng); let discarded1=rng_float(rng);
    var direction=cosine_direction(n,rng_pair(rng));
    let sh=unpack_sh(surfels[id].radiance);
    let dom=float3(dot(sh.c3.xyz,LUMA),dot(sh.c1.xyz,LUMA),dot(sh.c2.xyz,LUMA));
    let strength=sat(length(dom)/max(dot(sh.c0.xyz,LUMA),1e-4));
    if (strength>0.05 && rng_float(rng)<0.5*strength) {
        let guided=cosine_direction(normalize(dom),rng_pair(rng));
        if (dot(guided,n)>0.0) { direction=guided; }
    }
    let hit=closest(surfels[id].position,direction,0.0001*camera.settings.z,camera.settings.x);
    var depth=-1.0;
    var radiance=float3(0);
    if (hit.kind==0u) {
        if ((camera.counts.y&16u)!=0u) { radiance=max(float3(0),sky_radiance(direction)); }
    } else {
        depth=hit.t;
        let surface=load_static_surface(hit,direction);
        if (surface.valid) {
            if (surface.backface) { depth*=0.5; }
            radiance=surfel_surface_radiance(surface,rng);
        }
        
        
    }
    rays[slot]=pack_ray(direction,depth,sanitize_radiance(max(float3(0),radiance)),id);
}


void spawn_from_coverage(uint2 pixel, uint3 local_id, uint lane, Receiver r, float4 coverage) {
if (lane==0u) { spawn_vote = 0xffffffffu; }
    GroupMemoryBarrierWithGroupSync();
    var vote=0xffffffffu;
    var rng=rng_init(pixel,frame.counts.y);
    if (r.position_valid.w>0.0 && coverage.z!=0.0) {
        let level=level_at(r.position_valid.xyz);
        let ci=cell_index(cell_of(r.position_valid.xyz,level),level);
        if (grid[ci].count<512u) {
            vote=((uint(max(0.0,coverage.x))&255u)<<24u)|((uint(rng_float(rng)*65535.0)&65535u)<<8u)|(local_id.x<<4u)|local_id.y;
            InterlockedMin(spawn_vote,vote);
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if (vote==0xffffffffu || vote!=spawn_vote) { return; }
    let level=level_at(r.position_valid.xyz);
    let radius=cell_size(level);
    if (coverage.y<sq(radius*spacing(level))) { return; }
    let distance_to_camera=distance(r.position_valid.xyz,frame.camera_scale.xyz);
    let world_per_pixel=2.0*distance_to_camera/(frame.projection.x*frame.projection.y);
    if (rng_float(rng)>sat(3.0*sq(16.0*world_per_pixel/radius)) || distance_to_camera<=0.0) { return; }
    
    
    
    
    let dir=(r.position_valid.xyz-frame.camera_scale.xyz)/distance_to_camera;
    let tolerance=max(0.5,distance_to_camera*0.0005);
    trace_cull_mask=0x01u;
    let hit=closest(frame.camera_scale.xyz,dir,0.0,distance_to_camera+tolerance);
    if (hit.kind==0u || abs(hit.t-distance_to_camera)>tolerance) { return; }
    let surface=load_static_surface(hit,dir);
    if (!surface.valid || surface.backface || max3(surface.albedo)<=0.001 || max3(surface.emission)>=2.0) { return; }
    if (distance(surface.position,r.position_valid.xyz)>tolerance || dot(surface.normal,normalize(r.normal.xyz))<0.5) { return; }
    uint request = (uint)0; InterlockedAdd(pool[0].spawn_requests,1u, request);
    if (request>=8192u || request>=pool[0].dead_count) { return; }
    let id=dead[pool[0].dead_count-1u-request];
    let actual_radius=cell_size(level_at(surface.position));
    surfels[id]=djk_make_PackedSurfel(djk_zero_PackedSH(),pack_normal(surface.normal),surface.position,pack_radius(actual_radius));
    attachments[id]=uint4(hit.geometry_index,hit.primitive_index,djk_pack2x16float(hit.barycentrics),0u);
    store_state(id,djk_make_State(0u,0u,0u,1.0));
    
    
    let depth=moment_distance(actual_radius);
    for(var j=0u;j<16u;j++) { store_moment(id,j,float2(depth,sq(depth))); }
    InterlockedAdd(pool[0].births,1u);
}


[shader("compute")]
[numthreads(8, 8, 1)]
void spawn_surfels(uint3 gid : SV_DispatchThreadID, uint3 local_id : SV_GroupThreadID, uint lane : SV_GroupIndex) {
let pixel=gid.xy*2u;
    Receiver receiver = (Receiver)0;
    var coverage=float4(0);
    if (all(gid.xy<frame.screen.zw)) {
        receiver=receivers[pixel.x+pixel.y*frame.screen.x];
        coverage=coverage_output[gid.x+gid.y*frame.screen.z];
    }
    spawn_from_coverage(pixel,local_id,lane,receiver,coverage);
}


float3 decode_prepass_normal(float2 e) {
var n=float3(e,1.0-abs(e.x)-abs(e.y));
    let t=max(-n.z,0.0);
    n.x+=djk_select(t,-t,n.x>=0.0);
    n.y+=djk_select(t,-t,n.y>=0.0);
    return normalize(n);
}


Receiver prepass_receiver(uint2 pixel) {
var r=djk_make_Receiver(float4(0),float4(0));
    if (any(textureDimensions(prepass_depth)!=frame.screen.xy) || any(textureDimensions(prepass_normals,0)!=frame.screen.xy)) { return r; }
    let d=textureLoad(prepass_depth,int2(pixel),0);
    let e=textureLoad(prepass_normals,int2(pixel),0).xy;
    if (!(d>0.0 && d<=1.0 && all(abs(e)<=float2(1.0)))) { return r; }
    let uv=(float2(pixel)+0.5)/float2(frame.screen.xy);
    let h=mul(float4(2.0*uv.x-1.0,1.0-2.0*uv.y,d,1.0), placement.inverse_vp);
    if (!(abs(h.w)>1e-12)) { return r; }
    r.position_valid=float4(h.xyz/h.w,1.0);
    r.normal=float4(decode_prepass_normal(e),0.0);
    return r;
}


bool placement_history_valid(float3 position) {
if (placement.controls.x==0u) { return false; }
    let previous=mul(float4(position,1.0), placement.previous_vp);
    if (previous.w<=0.0) { return false; }
    let uv=previous.xy/previous.w*float2(0.5,-0.5)+0.5;
    if (!all(uv>=float2(0)) || !all(uv<=float2(1))) { return false; }
    let cell=min(uint2(uv*float2(frame.screen.zw)),frame.screen.zw-uint2(1u));
    let expected=previous.w*placement.scale.x;
    let stored=placement_history[placement.controls.z+cell.x+cell.y*frame.screen.z];
    return abs(expected-stored)<=expected*PLACEMENT_DISOCCLUSION;
}


bool placement_candidate(float3 p, float3 n, float4 position_radius, float3 normal, inout float coverage, inout float nearest) {
let delta=p-position_radius.xyz;
    let dist2=dot(delta,delta);
    if (dist2>=sq(position_radius.w)) { return false; }
    let dot_n=dot(n,normal);
    if (dot_n<=0.0) { return false; }
    coverage+=sat(dot_n)*radial_weight(dist2,position_radius.w);
    if (dot_n>0.5) { nearest=min(nearest,dist2); }
    return true;
}


[shader("compute")]
[numthreads(8, 8, 1)]
void spawn_atlas_surfels(uint3 gid : SV_DispatchThreadID, uint3 local_id : SV_GroupThreadID, uint lane : SV_GroupIndex, uint3 group : SV_GroupID) {
if (lane==0u) {
        placement_refresh = 0u;
        placement_cell_min = 0xffffffffu;
        placement_cell_max = 0u;
    }
    if (lane<4u) { placement_seen[lane] = 0u; }
    GroupMemoryBarrierWithGroupSync();

    
    let in_bounds=all(gid.xy<frame.screen.zw);
    var receiver=djk_make_Receiver(float4(0),float4(0));
    if (in_bounds) {
        receiver=prepass_receiver(gid.xy*2u);
        var depth=0.0;
        if (receiver.position_valid.w>0.0) {
            depth=dot(placement.depth_row,float4(receiver.position_valid.xyz,1.0));
            if (!placement_history_valid(receiver.position_valid.xyz)) {
                InterlockedOr(placement_refresh,1u);
            }
        }
        placement_history[placement.controls.w+gid.x+gid.y*frame.screen.z]=depth;
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane==0u) {
        let hash=(group.x*73856093u)^(group.y*19349663u);
        placement_refresh_uniform=djk_select(0u,1u,placement.controls.y!=0u
            || ((hash+frame.counts.y)%PLACEMENT_REFRESH_PERIOD)==0u
            || placement_refresh!=0u);
    }
    
    
    GroupMemoryBarrierWithGroupSync();
    if (placement_refresh_uniform==0u) { return; }

    let valid=in_bounds && receiver.position_valid.w>0.0;
    let p=receiver.position_valid.xyz;
    let n=receiver.normal.xyz;
    var level=0u;
    if (valid) {
        level=level_at(p);
        let cell=cell_index(cell_of(p,level),level);
        InterlockedMin(placement_cell_min,cell);
        InterlockedMax(placement_cell_max,cell);
    }
    GroupMemoryBarrierWithGroupSync();
    let shared_cell=placement_cell_min;
    var cached=0u;
    if (shared_cell==placement_cell_max) {
        cached=min(grid[shared_cell].count,PLACEMENT_LDS_SURFELS);
        let offset=grid[shared_cell].offset;
        for(var i=lane;i<cached;i+=64u) {
            let id=cell_ids[offset+i];
            placement_ids[i]=id;
            placement_position_radius[i]=float4(surfels[id].position,unpack_radius(surfels[id].radius));
            placement_normals[i]=float4(normalize(unpack_normal(surfels[id].normal)),0.0);
        }
    }
    
    GroupMemoryBarrierWithGroupSync();

    var coverage=0.0;
    var nearest=1e30;
    if (valid) {
        for(var l=level-min(level,1u);l<=min(level+1u,7u);l++) {
            let cell=cell_index(cell_of(p,l),l);
            let count=grid[cell].count;
            let offset=grid[cell].offset;
            
            let prefix=djk_select(0u,cached,l==level);
            for(var i=0u;i<prefix;i++) {
                if (placement_candidate(p,n,placement_position_radius[i],placement_normals[i].xyz,coverage,nearest)) {
                    let bit=1u<<(i&31u);
                    if ((placement_seen[i>>5u]&bit)==0u) { InterlockedOr(placement_seen[i>>5u],bit); }
                }
            }
            for(var i=prefix;i<count;i++) {
                let id=cell_ids[offset+i];
                let delta=p-surfels[id].position;
                let dist2=dot(delta,delta);
                let radius=unpack_radius(surfels[id].radius);
                if (dist2>=sq(radius)) { continue; }
                let dot_n=dot(n,normalize(unpack_normal(surfels[id].normal)));
                if (dot_n<=0.0) { continue; }
                if ((states[id].properties&(1u<<17u))==0u) {
                    InterlockedOr(states[id].properties,1u<<17u);
                }
                coverage+=sat(dot_n)*radial_weight(dist2,radius);
                if (dot_n>0.5) { nearest=min(nearest,dist2); }
            }
        }
    }
    GroupMemoryBarrierWithGroupSync();
    for(var i=lane;i<cached;i+=64u) {
        if ((placement_seen[i>>5u]&(1u<<(i&31u)))!=0u) {
            let id=placement_ids[i];
            if ((states[id].properties&(1u<<17u))==0u) {
                InterlockedOr(states[id].properties,1u<<17u);
            }
        }
    }
    spawn_from_coverage(gid.xy*2u,local_id,lane,receiver,float4(coverage,nearest,djk_select(0.0,1.0,valid),0.0));
}
