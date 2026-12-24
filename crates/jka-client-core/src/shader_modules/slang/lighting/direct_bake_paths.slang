// Direct-only path tracing bake
// DJK_ROW_MAJOR
// DJK_RAY_QUERY
#include "full_compat.slang"
struct RayIntersection { uint kind; uint instance_custom_data; uint geometry_index; uint primitive_index; float2 barycentrics; float4x3 object_to_world; float t; };

struct Receiver {
    float4 position;
    float4 normal;
};

struct Piece {
    float4 position_radius;
    float4 power_spread;
};

struct Params {
    float4 center_radius;
    float4 ex_half;
    float4 ey_half;
    float4 emitter_side;
    float4 intensity_cutoff_grid;
    float4 counts;
};

static const bool HAS_SPECIAL = true;

[[vk::binding(0, 0)]] RaytracingAccelerationStructure scene : register(t0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<Receiver> receivers : register(t1, space0);

uint djk_length_receivers() { uint n, stride; receivers.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] StructuredBuffer<Params> sources : register(t2, space0);

uint djk_length_sources() { uint n, stride; sources.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] StructuredBuffer<Piece> pieces : register(t3, space0);

uint djk_length_pieces() { uint n, stride; pieces.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] RWStructuredBuffer<float4> result : register(u4, space0);

uint djk_length_result() { uint n, stride; result.GetDimensions(n,stride); return n; }

float3 safe_normal(float3 v);

uint hash32(uint v);

float jitter(uint i, uint salt);

RayIntersection trace_hit(float3 origin, float3 direction, uint mask, uint flags, float start, float limit);

float visible(float3 origin, float3 light_point);

float form_factor(float3 center, float3 ex, float3 ey, float3 p, float3 n);

float cutoff_weight(Params params, float incident);

float4 rectangle(Params params, float3 p, float3 n);

float piece_weight(Params params, Piece piece, float3 p, float3 n);

float4 discrete(Params params, float3 p, float3 n);


float3 safe_normal(float3 v) {
return v * rsqrt(max(dot(v,v), 1e-20));
}


uint hash32(uint v) {
var x = v;
    x = (x ^ (x >> 16u)) * 0x7feb352du;
    x = (x ^ (x >> 15u)) * 0x846ca68bu;
    return x ^ (x >> 16u);
}


float jitter(uint i, uint salt) {
return (float(hash32(i ^ salt) >> 8u) + 0.5) / 16777216.0;
}


RayIntersection trace_hit(float3 origin, float3 direction, uint mask, uint flags, float start, float limit) {
RayQuery<RAY_FLAG_NONE> q;
    { RayDesc djk_ray; djk_ray.Origin = origin; djk_ray.Direction = direction; djk_ray.TMin = start; djk_ray.TMax = limit; q.TraceRayInline(scene, flags, mask, djk_ray); };
    while (true) {
        if ((!q.Proceed())) { break; }
        RayIntersection djk_candidate = (RayIntersection)0;
if ((q.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE)) { djk_candidate.kind = 1u; djk_candidate.instance_custom_data = q.CandidateInstanceID(); djk_candidate.geometry_index = q.CandidateGeometryIndex(); djk_candidate.primitive_index = q.CandidatePrimitiveIndex(); djk_candidate.barycentrics = q.CandidateTriangleBarycentrics(); djk_candidate.object_to_world = q.CandidateObjectToWorld4x3(); djk_candidate.t = q.CandidateTriangleRayT(); } if ((djk_candidate.kind == 1u)) { q.CommitNonOpaqueTriangleHit(); }
    }
    RayIntersection djk_hit = (RayIntersection)0;
if ((q.CommittedStatus() != COMMITTED_NOTHING)) { djk_hit.kind = uint(q.CommittedStatus()); djk_hit.instance_custom_data = q.CommittedInstanceID(); djk_hit.geometry_index = q.CommittedGeometryIndex(); djk_hit.primitive_index = q.CommittedPrimitiveIndex(); djk_hit.barycentrics = q.CommittedTriangleBarycentrics(); djk_hit.object_to_world = q.CommittedObjectToWorld4x3(); djk_hit.t = q.CommittedRayT(); }
return djk_hit;
}


float visible(float3 origin, float3 light_point) {
let delta = light_point - origin;
    let distance = length(delta);
    let limit = distance - 0.1;
    if ((limit <= 0.001)) { return 1.0; }
    let direction = delta / distance;
    let coplanar_tolerance = 0.001;
    
    let hit = trace_hit(origin, direction, djk_select(1u, 3u, HAS_SPECIAL),
        djk_select(0x204u, 0x200u, HAS_SPECIAL), 0.001, limit);
    if ((hit.kind == 0u)) { return 1.0; }
    if ((HAS_SPECIAL)) {
        if ((hit.instance_custom_data == 2u)) { return -1.0; }
        
        
        let near_hit = trace_hit(origin, direction, 2u, 0x204u,
            max(0.001, hit.t - coplanar_tolerance), min(limit, hit.t + coplanar_tolerance));
        if ((near_hit.kind != 0u)) { return -1.0; }
    }
    return 0.0;
}


float form_factor(float3 center, float3 ex, float3 ey, float3 p, float3 n) {
let d = center - p;
    float3 corners[4] = {d-ex-ey, d+ex-ey, d+ex+ey, d-ex+ey};
    float3 clipped[8] = {};
    var count = 0u;
    for (var i=0u; i<4u; i++) {
        let a=corners[i]; let b=corners[(i+1u)%4u];
        let da=dot(a,n); let db=dot(b,n);
        if ((da>0.0)) { clipped[count]=a; count++; }
        if (((da>0.0)!=(db>0.0))) { clipped[count]=a+(b-a)*(da/(da-db)); count++; }
    }
    if ((count<3u)) { return 0.0; }
    var sum=float3(0.0);
    for (var i=0u; i<count; i++) {
        let a=safe_normal(clipped[i]); let b=safe_normal(clipped[(i+1u)%count]);
        let x=clamp(dot(a,b),-1.0,1.0); let y=abs(x);
        let v=(0.8543985+(0.4965155+0.0145206*y)*y)/(3.417594+(4.1616724+y)*y);
        let k=djk_select(0.5*rsqrt(max(1.0-x*x,1e-7))-v,v,x>0.0);
        sum+=cross(a,b)*k;
    }
    return abs(dot(sum,n));
}


float cutoff_weight(Params params, float incident) {
let max_rgb=params.intensity_cutoff_grid.y;
    if ((max_rgb < 0.0)) { return 1.0; }
    
    return clamp(incident * max_rgb * 1024.0 - 1.0, 0.0, 1.0);
}


float4 rectangle(Params params, float3 p, float3 n) {
let center=params.center_radius.xyz;
    let radius=params.center_radius.w;
    let ex=params.ex_half.xyz; let ey=params.ey_half.xyz;
    let ln=params.emitter_side.xyz;
    let side=dot(p-center,ln);
    if ((params.emitter_side.w==0.0 && side<=0.0)) { return float4(0.0); }
    let distance=length(center+ln*8.0-p);
    if ((radius<=0.0 || distance>=radius)) { return float4(0.0); }
    let r=distance/radius; let r2=r*r; let r4=r2*r2;
    let scale=3.0*params.intensity_cutoff_grid.x/(4.0*max(params.ex_half.w,1.0)*max(params.ey_half.w,1.0))*max(0.0,1.0-r4*r4);
    let incident=form_factor(center,ex,ey,p,n)*scale;
    let fade=cutoff_weight(params, incident);
    if ((incident<=1e-8 || fade<=0.0)) { return float4(0.0); }
    let nx=uint(params.intensity_cutoff_grid.z); let ny=uint(params.intensity_cutoff_grid.w);
    let origin=p+n*0.5;
    let offset=ln*djk_select(-0.1,0.1,side>=0.0);
    
    
    
    
    var total=0.0; var lit=0.0; var rays=0.0;
    var positive=0u;
    float weights[32] = {};
    float visibility[32] = {};
    let seed=uint(params.counts.w);
    for (var y=0u; y<ny; y++) {
        for (var x=0u; x<nx; x++) {
            let i=y*nx+x;
            let u=2.0*(float(x)+jitter(i,seed^0x53a9e219u))/float(nx)-1.0;
            let v=2.0*(float(y)+jitter(i,seed^0x6d2b79f5u))/float(ny)-1.0;
            let light_point=center+ex*u+ey*v;
            let d=light_point-p; let d2=max(dot(d,d),1e-6); let direction=d*rsqrt(d2);
            let w=max(dot(n,direction),0.0)*abs(dot(ln,direction))/d2;
            if ((w<=0.0)) { continue; }
            let vis=visible(origin,light_point+offset); rays+=1.0;
            if ((vis<0.0)) { return float4(incident*fade,0.0,1.0,rays); }
            weights[i]=w; visibility[i]=vis; positive+=1u;
            total+=w; lit+=w*vis;
        }
    }
    
    
    
    
    if ((params.counts.z>1.5 && total>0.0 && ((lit>0.0 && lit<total) || positive<nx*ny))) {
        for (var y=0u; y<ny; y++) {
            for (var x=0u; x<nx; x++) {
                let i=y*nx+x;
                let w=weights[i]; let vis=visibility[i];
                var mixed=false;
                for (var yy=max(int(y)-1,0); yy<=min(int(y)+1,int(ny)-1); yy++) {
                    for (var xx=max(int(x)-1,0); xx<=min(int(x)+1,int(nx)-1); xx++) {
                        let j=uint(yy)*nx+uint(xx);
                        if ((weights[j]>0.0 && (w<=0.0 || abs(visibility[j]-vis)>0.0625))) { mixed=true; }
                        if ((w>0.0 && weights[j]<=0.0)) { mixed=true; }
                    }
                }
                if ((!mixed)) { continue; }
                let u=2.0*(float(x)+1.0-jitter(i,seed^0x53a9e219u))/float(nx)-1.0;
                let v=2.0*(float(y)+1.0-jitter(i,seed^0x6d2b79f5u))/float(ny)-1.0;
                let djk_point=center+ex*u+ey*v;
                let d=djk_point-p; let d2=max(dot(d,d),1e-6); let direction=d*rsqrt(d2);
                let w2=max(dot(n,direction),0.0)*abs(dot(ln,direction))/d2;
                var vis2=0.0;
                if ((w2>0.0)) {
                    vis2=visible(origin,djk_point+offset); rays+=1.0;
                    if ((vis2<0.0)) { return float4(incident*fade,0.0,1.0,rays); }
                }
                total+=0.5*(w2-w); lit+=0.5*(w2*vis2-w*vis);
            }
        }
    }
    
    if ((total<=0.0)) { return float4(incident*fade,0.0,1.0,rays); }
    return float4(incident*fade,incident*fade*clamp(lit/total,0.0,1.0),0.0,rays);
}


float piece_weight(Params params, Piece piece, float3 p, float3 n) {
let d=piece.position_radius.xyz-p;
    let distance=length(d); let radius=piece.position_radius.w;
    if ((distance<=0.0001 || distance>=radius)) { return 0.0; }
    let direction=d/distance;
    var emission=1.0;
    let ln=params.emitter_side.xyz;
    if ((dot(ln,ln)>0.5)) {
        let c=dot(ln,-direction);
        emission=djk_select(max(c,0.0),abs(c),params.emitter_side.w!=0.0);
    }
    let base=piece.power_spread.x * max(dot(n,direction),0.0)*emission;
    if ((piece.power_spread.z!=0.0)) {
        let spread=piece.power_spread.y;
        return base/max(256.0,distance*distance+spread*spread);
    }
    let f=max(0.0,1.0-distance/radius);
    return base*f*f*0.35;
}


float4 discrete(Params params, float3 p, float3 n) {
let count=uint(params.counts.y);
    var incident=0.0;
    for (var i=0u; i<count; i++) { incident+=piece_weight(params, pieces[uint(params.ex_half.w)+i],p,n); }
    let fade=cutoff_weight(params, incident);
    if ((incident<=1e-8 || fade<=0.0)) { return float4(0.0); }
    var lit=0.0; var rays=0.0;
    for (var i=0u; i<count; i++) {
        let w=piece_weight(params, pieces[uint(params.ex_half.w)+i],p,n);
        if ((w<=0.0)) {continue;}
        let vis=visible(p+n*0.5,pieces[uint(params.ex_half.w)+i].position_radius.xyz); rays+=1.0;
        if ((vis<0.0)) {return float4(incident*fade,0.0,1.0,rays);}
        lit+=w*vis;
    }
    return float4(incident*fade,lit*fade,0.0,rays);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
let i=id.x;
    if ((i>=uint(sources[0].counts.x))) {return;}
    let r=receivers[i];
    let params=sources[uint(r.position.w)];
    let n=safe_normal(r.normal.xyz);
    if ((dot(n,n)<0.5)) {result[i]=float4(0.0);return;}
    if ((params.counts.z!=0.0)) {result[i]=rectangle(params,r.position.xyz,n);}
    else {result[i]=discrete(params,r.position.xyz,n);}
}
