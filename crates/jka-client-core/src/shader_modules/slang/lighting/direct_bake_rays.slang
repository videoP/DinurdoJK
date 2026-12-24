// Direct bake hardware visibility queries
// DJK_ROW_MAJOR
// DJK_RAY_QUERY
#include "full_compat.slang"
struct RayIntersection { uint kind; uint instance_custom_data; uint geometry_index; uint primitive_index; float2 barycentrics; float4x3 object_to_world; float t; };

struct Ray {
    float4 origin;
    float4 direction;
};

[[vk::binding(0, 0)]] RaytracingAccelerationStructure scene : register(t0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<Ray> rays : register(t1, space0);

uint djk_length_rays() { uint n, stride; rays.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] RWStructuredBuffer<float> results : register(u2, space0);

uint djk_length_results() { uint n, stride; results.GetDimensions(n,stride); return n; }

float closest(Ray r, uint mask, float limit);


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


[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
let i=id.x;
    if (i>=djk_length_rays()) {return;}
    let r=rays[i];
    if (r.direction.w<=0.001 || dot(r.direction.xyz,r.direction.xyz)<0.5) {results[i]=-1.0;return;}
    let hit=closest(r,1u,r.direction.w);
    var limit=r.direction.w;
    if (hit>=0.0) {limit=min(limit,hit+0.001);}
    if (closest(r,2u,limit)>=0.0) {results[i]=-2.0;} else {results[i]=hit;}
}
