// Direct bake fixture integration
// DJK_ROW_MAJOR
// DJK_RAY_QUERY
#include "full_compat.slang"
struct RayIntersection { uint kind; uint instance_custom_data; uint geometry_index; uint primitive_index; float2 barycentrics; float4x3 object_to_world; float t; };

struct Ray {
    float4 origin;
    float4 direction;
};

struct Receiver {
    float4 position;
    float4 normal;
};

Ray djk_make_Ray(float4 v_origin, float4 v_direction) { Ray r = (Ray)0; r.origin = v_origin; r.direction = v_direction; return r; }

[[vk::binding(0, 0)]] RaytracingAccelerationStructure scene : register(t0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<Receiver> receivers : register(t1, space0);

uint djk_length_receivers() { uint n, stride; receivers.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] StructuredBuffer<float4> params : register(t2, space0);

uint djk_length_params() { uint n, stride; params.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] RWStructuredBuffer<float4> results : register(u3, space0);

uint djk_length_results() { uint n, stride; results.GetDimensions(n,stride); return n; }

float closest(Ray r, uint mask, float limit);

float3 safe_normal(float3 v);

float vis(float3 origin, float3 dest, inout bool special, inout uint count);

float form(float3 center, float3 ex, float3 ey, float3 p, float3 n);

float piece_weight(float4 pr, float4 e, float3 p, float3 n);

float cutoff(float incident);


float closest(Ray r, uint mask, float limit) {
RayQuery<RAY_FLAG_NONE> q;
    { RayDesc djk_ray; djk_ray.Origin = r.origin.xyz; djk_ray.Direction = r.direction.xyz; djk_ray.TMin = 0.001; djk_ray.TMax = limit; q.TraceRayInline(scene, 0x200u, mask, djk_ray); };
    while (true) { if ((!q.Proceed())) { break; }
        RayIntersection djk_candidate = (RayIntersection)0;
if ((q.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE)) { djk_candidate.kind = 1u; djk_candidate.instance_custom_data = q.CandidateInstanceID(); djk_candidate.geometry_index = q.CandidateGeometryIndex(); djk_candidate.primitive_index = q.CandidatePrimitiveIndex(); djk_candidate.barycentrics = q.CandidateTriangleBarycentrics(); djk_candidate.object_to_world = q.CandidateObjectToWorld4x3(); djk_candidate.t = q.CandidateTriangleRayT(); } if ((djk_candidate.kind == 1u)) { q.CommitNonOpaqueTriangleHit(); }
    }
    RayIntersection h = (RayIntersection)0;
if ((q.CommittedStatus() != COMMITTED_NOTHING)) { h.kind = uint(q.CommittedStatus()); h.instance_custom_data = q.CommittedInstanceID(); h.geometry_index = q.CommittedGeometryIndex(); h.primitive_index = q.CommittedPrimitiveIndex(); h.barycentrics = q.CommittedTriangleBarycentrics(); h.object_to_world = q.CommittedObjectToWorld4x3(); h.t = q.CommittedRayT(); }
    if (h.kind == 0u) { return -1.0; }
    return h.t;
}


float3 safe_normal(float3 v) {
let d=dot(v,v); if (d<=1e-20) {return float3(0.0);} return v*rsqrt(d);
}


float vis(float3 origin, float3 dest, inout bool special, inout uint count) {
let delta=dest-origin; let distance=length(delta)-0.1;
    if (distance<=0.001) {return 1.0;}
    count = count + 1u;
    let r=djk_make_Ray(float4(origin,0.0),float4(safe_normal(delta),distance));
    let hit=closest(r,1u,distance);
    var limit=distance; if (hit>=0.0) {limit=min(limit,hit+0.001);}
    if (closest(r,2u,limit)>=0.0) {special = true;}
    return djk_select(1.0,0.0,hit>=0.0);
}


float form(float3 center, float3 ex, float3 ey, float3 p, float3 n) {
let d=center-p; float3 corners[4] = {d-ex-ey, d+ex-ey, d+ex+ey, d-ex+ey};
    float3 clipped[8] = {}; var len=0u;
    for(var i=0u;i<4u;i++){let a=corners[i];let b=corners[(i+1u)%4u];let da=dot(a,n);let db=dot(b,n);
        if (da>0.0) {clipped[len]=a;len++;}
        if ((da>0.0)!=(db>0.0)) {clipped[len]=a+(b-a)*(da/(da-db));len++;}
    }
    if (len<3u) {return 0.0;}
    var sum=float3(0.0);
    for(var i=0u;i<len;i++){let a=safe_normal(clipped[i]);let b=safe_normal(clipped[(i+1u)%len]);
        let x=clamp(dot(a,b),-1.0,1.0);let y=abs(x);
        let v=(0.8543985+(0.4965155+0.0145206*y)*y)/(3.417594+(4.1616724+y)*y);
        let k=djk_select(0.5/sqrt(max(1.0-x*x,1e-7))-v,v,x>0.0);sum+=cross(a,b)*k;
    }
    return abs(dot(sum,n));
}


float piece_weight(float4 pr, float4 e, float3 p, float3 n) {
let delta=pr.xyz-p;let d=length(delta);if (d<=0.0001 || d>=pr.w) {return 0.0;}
    let toward=delta/d;let facing=max(dot(n,toward),0.0);let ln=params[0].xyz;
    var emission=1.0;if (dot(ln,ln)>0.5) {let v=dot(ln,-toward);emission=djk_select(max(v,0.0),abs(v),params[0].w>0.5);}
    if (e.z>0.5) {return e.x*facing*emission/max(d*d+e.y*e.y,256.0);}
    let f=max(1.0-d/pr.w,0.0);return e.x*facing*emission*f*f*0.35;
}


float cutoff(float incident) {
let c=params[3].z;if (c<0.0) {return 1.0;}return clamp((incident*c-0.0009765625)/0.0009765625,0.0,1.0);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void fixture_main(uint3 id : SV_DispatchThreadID) {
let i=id.x;if (i>=djk_length_receivers()) {return;}
    let r=receivers[i];let p=r.position.xyz;let n=r.normal.xyz;let origin=p+n*0.5;
    var special=false;var count=0u;var total=0.0;var lit=0.0;
    let nx=uint(params[2].w);let ny=uint(params[3].x);let aa=params[3].y;
    if (nx>0u && ny>0u) {
        let ln=params[0].xyz;let center=params[1].xyz;let ex=params[2].xyz;let ey=cross(ln,safe_normal(ex))*params[1].w;
        let side=dot(p-center,ln);let distance=length(center+ln*8.0-p);let radius=params[3].w;
        if ((params[0].w<0.5 && side<=0.0) || distance>=radius) {results[i]=float4(0.0);return;}
        let scale=3.0*params[5].x/(4.0*max(length(ex),1.0)*max(params[1].w,1.0))*clamp(1.0-pow(distance/radius,8.0),0.0,1.0);
        let full=form(center,ex,ey,p,n)*scale;let fade=cutoff(full);
        if (full<=0.0 || fade<=0.0) {results[i]=float4(0.0);return;}
        let sx=ex/float(nx);let sy=ey/float(ny);let offset=ln*djk_select(-0.1,0.1,side>=0.0);
        float weights[16] = {};float pilot[16] = {};
        for(var y=0u;y<ny;y++){for(var x=0u;x<nx;x++){
            let j=y*nx+x;let c=center+sx*(2.0*float(x)+1.0-float(nx))+sy*(2.0*float(y)+1.0-float(ny));
            let w=form(c,sx,sy,p,n)*scale;weights[j]=w; if (w>0.0) {pilot[j]=vis(origin,c+offset,special,count);total+=w;}
        }}
        for(var y=0u;y<ny;y++){for(var x=0u;x<nx;x++){
            let j=y*nx+x;let w=weights[j];let v=pilot[j];if (w<=0.0) {continue;}
            var mixed=false;
            if (aa>=2.0) {
                for(var yy=max(int(y)-1,0);yy<=min(int(y)+1,int(ny)-1);yy++) {for(var xx=max(int(x)-1,0);xx<=min(int(x)+1,int(nx)-1);xx++){
                    let k=uint(yy)*nx+uint(xx);if (weights[k]>0.0 && abs(pilot[k]-v)>0.0625) {mixed=true;}
                }}
            }
            if (!mixed) {lit+=w*v;continue;}
            let c=center+sx*(2.0*float(x)+1.0-float(nx))+sy*(2.0*float(y)+1.0-float(ny));let dx=sx*0.5;let dy=sy*0.5;
            var st=0.0;var sl=0.0;
            for(var cy=0u;cy<2u;cy++){for(var cx=0u;cx<2u;cx++){
                let child=c+dx*(2.0*float(cx)-1.0)+dy*(2.0*float(cy)-1.0);let cw=form(child,dx,dy,p,n)*scale;
                if (cw>0.0) {st+=cw;sl+=cw*vis(origin,child+offset,special,count);}
            }}
            var cv=v;if (st>0.0) {cv=sl/st;}lit+=w*cv;
        }}
        var resolved=0.0;if (total>0.0) {resolved=full*clamp(lit/total,0.0,1.0);}
        results[i]=float4(full*fade,resolved*fade,float(count),djk_select(0.0,1.0,special));return;
    }
    for(var j=4u;j+1u<djk_length_params();j+=2u){total+=piece_weight(params[j],params[j+1u],p,n);}
    let fade=cutoff(total);if (fade<=0.0 || total<=0.0) {results[i]=float4(0.0);return;}
    for(var j=4u;j+1u<djk_length_params();j+=2u){let w=piece_weight(params[j],params[j+1u],p,n);if (w>0.0) {lit+=w*vis(origin,params[j].xyz,special,count);}}
    results[i]=float4(total*fade,lit*fade,float(count),djk_select(0.0,1.0,special));
}
