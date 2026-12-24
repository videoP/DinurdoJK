// Resident direct photon bake
// DJK_ROW_MAJOR
// DJK_RAY_QUERY
#include "full_compat.slang"
struct RayIntersection { uint kind; uint instance_custom_data; uint geometry_index; uint primitive_index; float2 barycentrics; float4x3 object_to_world; float t; };

struct Photon {
    float4 position;
    float3 normal;
    uint patch_group;
    float3 incoming;
    uint next;
};

struct Job {
    uint first;
    uint count;
    float cell;
    uint batch;
};

struct Bucket {
    uint tag;
    uint head;
    uint seen;
    uint offset;
};

struct Replacement {
    uint4 index;
    Photon photon;
};

struct Receiver {
    float4 position;
    float3 normal;
    uint patch_group;
};

Photon djk_make_Photon(float4 v_position, float3 v_normal, uint v_patch_group, float3 v_incoming, uint v_next) { Photon r = (Photon)0; r.position = v_position; r.normal = v_normal; r.patch_group = v_patch_group; r.incoming = v_incoming; r.next = v_next; return r; }

[[vk::binding(0, 0)]] RaytracingAccelerationStructure scene : register(t0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<float4> emitter : register(t1, space0);

uint djk_length_emitter() { uint n, stride; emitter.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] StructuredBuffer<float4> normals : register(t2, space0);

uint djk_length_normals() { uint n, stride; normals.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] RWStructuredBuffer<Photon> photons : register(u3, space0);

uint djk_length_photons() { uint n, stride; photons.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] RWStructuredBuffer<uint> fallback : register(u4, space0);

uint djk_length_fallback() { uint n, stride; fallback.GetDimensions(n,stride); return n; }

[[vk::binding(5, 0)]] ConstantBuffer<Job> job : register(b5, space0);

[[vk::binding(6, 0)]] RWStructuredBuffer<Bucket> buckets : register(u6, space0);

uint djk_length_buckets() { uint n, stride; buckets.GetDimensions(n,stride); return n; }

[[vk::binding(7, 0)]] RWStructuredBuffer<uint> retained : register(u7, space0);

uint djk_length_retained() { uint n, stride; retained.GetDimensions(n,stride); return n; }

[[vk::binding(8, 0)]] RWStructuredBuffer<uint> allocation : register(u8, space0);

uint djk_length_allocation() { uint n, stride; allocation.GetDimensions(n,stride); return n; }

[[vk::binding(9, 0)]] StructuredBuffer<Replacement> replacements : register(t9, space0);

uint djk_length_replacements() { uint n, stride; replacements.GetDimensions(n,stride); return n; }

[[vk::binding(10, 0)]] StructuredBuffer<Receiver> receivers : register(t10, space0);

uint djk_length_receivers() { uint n, stride; receivers.GetDimensions(n,stride); return n; }

[[vk::binding(11, 0)]] RWStructuredBuffer<float> results : register(u11, space0);

uint djk_length_results() { uint n, stride; results.GetDimensions(n,stride); return n; }

static const float PI = 3.141592653589793;

static const uint CAP = 128u;

uint hash_u32(uint v);

float sample01(uint i, uint dim);

float4 direction(float3 n0, bool two, uint i);

RayIntersection closest(float3 origin, float3 dir, uint mask, float limit);

void request_cpu(uint i);

int3 cell_key(float3 p);

uint cell_tag(int3 k);

uint claim_bucket(int3 k);

uint find_bucket(int3 k);


uint hash_u32(uint v) {
var x=v; x=x^(x>>16u);x=x*0x7feb352du;x=x^(x>>15u);x=x*0x846ca68bu;return x^(x>>16u);
}


float sample01(uint i, uint dim) {
return (float(hash_u32(i+dim*0x9e3779b9u)>>8u)+0.5)*(1.0/16777216.0);
}


float4 direction(float3 n0, bool two, uint i) {
let u=sample01(i,3u);let phi=2.0*PI*sample01(i,4u);let s=sin(phi);let c=cos(phi);
    if (dot(n0,n0)<0.5) {
        let z=1.0-2.0*u;let r=sqrt(max(1.0-z*z,0.0));return float4(r*c,r*s,z,4.0*PI);
    }
    let n=djk_select(n0,-n0,two && sample01(i,5u)<0.5);
    
    let sign_z=djk_select(-1.0,1.0,n.z>=0.0);let a=-1.0/(sign_z+n.z);let b=n.x*n.y*a;
    let x=float3(1.0+sign_z*n.x*n.x*a,sign_z*b,-sign_z*n.x);
    let y=float3(b,sign_z+n.y*n.y*a,-n.y);let r=sqrt(u);
    return float4(x*(r*c)+y*(r*s)+n*sqrt(1.0-u),PI*djk_select(1.0,2.0,two));
}


RayIntersection closest(float3 origin, float3 dir, uint mask, float limit) {
RayQuery<RAY_FLAG_NONE> q;
    { RayDesc djk_ray; djk_ray.Origin = origin; djk_ray.Direction = dir; djk_ray.TMin = 0.001; djk_ray.TMax = limit; q.TraceRayInline(scene, 0x200u, mask, djk_ray); };
    while (true) {if (!q.Proceed()) {break;} RayIntersection djk_candidate = (RayIntersection)0;
if ((q.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE)) { djk_candidate.kind = 1u; djk_candidate.instance_custom_data = q.CandidateInstanceID(); djk_candidate.geometry_index = q.CandidateGeometryIndex(); djk_candidate.primitive_index = q.CandidatePrimitiveIndex(); djk_candidate.barycentrics = q.CandidateTriangleBarycentrics(); djk_candidate.object_to_world = q.CandidateObjectToWorld4x3(); djk_candidate.t = q.CandidateTriangleRayT(); } if ((djk_candidate.kind == 1u)) {q.CommitNonOpaqueTriangleHit();}}
    RayIntersection djk_hit = (RayIntersection)0;
if ((q.CommittedStatus() != COMMITTED_NOTHING)) { djk_hit.kind = uint(q.CommittedStatus()); djk_hit.instance_custom_data = q.CommittedInstanceID(); djk_hit.geometry_index = q.CommittedGeometryIndex(); djk_hit.primitive_index = q.CommittedPrimitiveIndex(); djk_hit.barycentrics = q.CommittedTriangleBarycentrics(); djk_hit.object_to_world = q.CommittedObjectToWorld4x3(); djk_hit.t = q.CommittedRayT(); }
return djk_hit;
}


void request_cpu(uint i) {
uint dst = (uint)0; InterlockedAdd(fallback[0],1u, dst);fallback[1u+dst] = i;
}


[shader("compute")]
[numthreads(64, 1, 1)]
void emit_main(uint3 id : SV_DispatchThreadID) {
let i=job.first+id.x;if (id.x>=job.batch || i>=job.count) {return;}
    photons[i]=djk_make_Photon(float4(0.0),float3(0.0),0u,float3(0.0),0u);
    let n=emitter[0].xyz;let dir_pdf=direction(n,emitter[0].w!=0.0,i);let dir=dir_pdf.xyz;
    let kind=uint(emitter[1].x);float3 origin = (float3)0;float ray_range = (float)0;float scale = (float)0;var spread=0.0;
    if (kind==0u) {
        let center=emitter[2].xyz;let side=djk_select(-1.0,1.0,dot(dir,n)>=0.0);
        origin=center+emitter[3].xyz*(sample01(i,0u)*2.0-1.0)+emitter[4].xyz*(sample01(i,1u)*2.0-1.0)+n*(side*0.1);
        ray_range=emitter[4].w;scale=3.0*emitter[3].w*(dir_pdf.w/PI);
    } else {
        let count=uint(emitter[1].y);let j=min(uint(sample01(i,2u)*float(count)),count-1u);
        let p=emitter[2u+2u*j];let e=emitter[3u+2u*j];origin=p.xyz;ray_range=p.w;scale=dir_pdf.w*e.x;spread=e.y;
    }
    if (!(ray_range>0.001) || dot(dir,dir)<0.5) {request_cpu(i);return;}
    let hit=closest(origin,dir,1u,ray_range);var limit=ray_range;
    if (hit.kind!=0u) {limit=min(limit,hit.t+0.001);}
    if (emitter[1].z!=0.0) {let special_hit=closest(origin,dir,2u,limit);if (special_hit.kind!=0u) {request_cpu(i);return;}}
    if (hit.kind==0u) {return;}
    if (!(hit.t>=0.0 && hit.t<=ray_range) || hit.primitive_index>=djk_length_normals()) {request_cpu(i);return;}
    var normal=normals[hit.primitive_index].xyz;if (dot(normal,dir)>0.0) {normal=-normal;}
    if (dot(normal,normal)<=0.5) {return;}
    let p=origin+dir*hit.t;let d=distance(p,origin);float correction = (float)0;
    if (kind==0u) {let center=emitter[2].xyz+n*8.0;correction=clamp(1.0-pow(distance(p,center)/emitter[2].w,8.0),0.0,1.0);}
    else if (kind==1u) {correction=d*d/max(d*d+spread*spread,256.0);}
    else {let a=max(0.0,1.0-d/ray_range);correction=d*d*a*a*0.35;}
    let power=scale*correction/float(job.count);
    if (power>0.0 && power<3.4e38) {photons[i]=djk_make_Photon(float4(p,power),normal,0u,-dir,0u);}
}


[shader("compute")]
[numthreads(64, 1, 1)]
void patch_main(uint3 id : SV_DispatchThreadID) {
if (id.x>=djk_length_replacements()) {return;}
    let r=replacements[id.x];if (r.index.x<djk_length_photons()) {photons[r.index.x]=r.photon;}
}


int3 cell_key(float3 p) {
return int3(floor(p/job.cell));
}


uint cell_tag(int3 k) {
let h=hash_u32(asuint(k.x)^hash_u32(asuint(k.y)+0x9e3779b9u)^hash_u32(asuint(k.z)+0x85ebca6bu));
    return djk_select(h,1u,h==0u);
}


uint claim_bucket(int3 k) {
let tag=cell_tag(k);let mask=djk_length_buckets()-1u;var b=tag&mask;
    
    
    for(var probe=0u;probe<2u*djk_length_buckets();probe++) {
        uint v_old = 0u; InterlockedCompareExchange(buckets[b].tag, 0u, tag, v_old);
        if (v_old == 0u || v_old==tag) {return b;}
        if (v_old!=0u) {b=(b+1u)&mask;}
    }
    return 0xffffffffu;
}


uint find_bucket(int3 k) {
let tag=cell_tag(k);let mask=djk_length_buckets()-1u;var b=tag&mask;
    for(var j=0u;j<=mask;j++) {
        let v=buckets[b].tag;if (v==tag) {return b;}if (v==0u) {break;}
        b=(b+1u)&mask;
    }
    return 0xffffffffu;
}


[shader("compute")]
[numthreads(64, 1, 1)]
void link_main(uint3 id : SV_DispatchThreadID) {
let i=id.x;if (i>=job.count || photons[i].position.w<=0.0) {return;}
    let b=claim_bucket(cell_key(photons[i].position.xyz));
    if (b==0xffffffffu) {allocation[1] = 1u;return;}
    
    
    uint old; InterlockedExchange(buckets[b].head, i+1u, old);photons[i].next=old;
    InterlockedAdd(buckets[b].seen,1u);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void compact_main(uint3 id : SV_DispatchThreadID) {
let b=id.x;if (b>=djk_length_buckets()) {return;}
    let seen=buckets[b].seen;if (seen==0u) {return;}
    let keep=min(seen,CAP);uint offset = (uint)0; InterlockedAdd(allocation[0],keep, offset);buckets[b].offset=offset;
    var node=buckets[b].head;var j=0u;
    
    
    while (node!=0u && j<seen) {
        let i=node-1u;let next=photons[i].next;
        var slot=j;if (j>=CAP) {slot=hash_u32(i^0x59a2d9f3u)%(j+1u);}
        if (slot<keep) {retained[offset+slot]=i;}j+=1u;node=next;
    }
}


[shader("compute")]
[numthreads(64, 1, 1)]
void gather_main(uint3 id : SV_DispatchThreadID) {
let i=id.x;if (i>=djk_length_receivers()) {return;}
    if (allocation[1]!=0u) {results[i]=-1.0;return;}
    let r=receivers[i];let p=r.position.xyz;let n=r.normal;let upper=r.position.w;
    if (upper<=1e-8) {results[i]=0.0;return;}
    let r2=job.cell*job.cell;let k=cell_key(p);var total=0.0;
    for(var z=-1;z<=1;z++){for(var y=-1;y<=1;y++){for(var x=-1;x<=1;x++){
        let wanted=k+float3(x,y,z);let b=find_bucket(wanted);if (b==0xffffffffu) {continue;}let seen=buckets[b].seen;if (seen==0u) {continue;}
        let keep=min(seen,CAP);let weight=float(seen)/float(keep);let offset=buckets[b].offset;
        for(var j=0u;j<keep;j++) {
            let q=photons[retained[offset+j]];
            
            
            if (any(cell_key(q.position.xyz)!=wanted)) {continue;}
            let rp=r.patch_group;let qp=q.patch_group;
            if (rp!=0u && qp!=0u && rp!=qp) {continue;}
            if (dot(n,q.normal)<0.65) {continue;}
            let delta=q.position.xyz-p;let h=dot(delta,q.normal);if (abs(h)>1.0) {continue;}
            let d2=max(dot(delta,delta)-h*h,0.0);if (d2>=r2) {continue;}
            let cosine=max(dot(q.normal,q.incoming),0.001);let shading=min(max(dot(n,q.incoming),0.0)/cosine,4.0);
            total+=q.position.w*weight*shading*(1.0-d2/r2);
        }
    }}}
    results[i]=clamp(total*2.0/(PI*r2),0.0,upper);
}
