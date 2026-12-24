// Baked sky visibility
// DJK_ROW_MAJOR
// DJK_RAY_QUERY
#include "full_compat.slang"
struct RayIntersection { uint kind; uint instance_custom_data; uint geometry_index; uint primitive_index; float2 barycentrics; float4x3 object_to_world; float t; };

struct Receiver {
    float4 position;
    float4 normal;
};

struct SkyResult {
    uint visible_count;
    uint special[4];
};

[[vk::binding(0, 0)]] RaytracingAccelerationStructure scene : register(t0, space0);

[[vk::binding(1, 0)]] StructuredBuffer<Receiver> receivers : register(t1, space0);

uint djk_length_receivers() { uint n, stride; receivers.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] RWStructuredBuffer<SkyResult> results : register(u2, space0);

uint djk_length_results() { uint n, stride; results.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] ConstantBuffer<uint4> params : register(b3, space0);

groupshared uint open_count;

groupshared uint exceptional[4];

float closest(float3 origin, float3 direction, uint mask, float limit);


float closest(float3 origin, float3 direction, uint mask, float limit) {
if (limit <= 0.001) { return -1.0; }
    RayQuery<RAY_FLAG_NONE> q;
    { RayDesc djk_ray; djk_ray.Origin = origin; djk_ray.Direction = direction; djk_ray.TMin = 0.001; djk_ray.TMax = limit; q.TraceRayInline(scene, 0x200u, mask, djk_ray); };
    while (true) {
        if (!q.Proceed()) { break; }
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
void main(uint3 group : SV_GroupID, uint lane : SV_GroupIndex) {
if (lane == 0u) { open_count = 0u; }
    if (lane < 4u) { exceptional[lane] = 0u; }
    GroupMemoryBarrierWithGroupSync();
    let r = receivers[group.x];
    let n = r.normal.xyz;
    let t = normalize(cross(n, djk_select(float3(1.0,0.0,0.0), float3(0.0,1.0,0.0), abs(n.y) < 0.9)));
    let b = cross(n, t);
    let origin = r.position.xyz + n * 0.5;
    for (var i = lane; i < params.y; i += 64u) {
        let u = (float(i) + 0.5) / float(params.y);
        let phi = float(i) * 2.3999631;
        let radius = sqrt(u);
        let d = normalize(t * (radius * cos(phi)) + b * (radius * sin(phi)) + n * sqrt(1.0-u));
        var dist = 131072.0;
        if (params.z == 0u) { dist = closest(origin,d,4u,dist); }
        if (dist < 0.0) { continue; }
        let limit = max(0.0, dist-0.1);
        if (closest(origin,d,1u,limit) >= 0.0) { continue; }
        if (params.w != 0u && closest(origin,d,2u,limit) >= 0.0) {
            InterlockedOr(exceptional[i/32u], 1u << (i%32u));
        } else { InterlockedAdd(open_count, 1u); }
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane == 0u) {
        SkyResult result = (SkyResult)0;
        result.visible_count = open_count;
        for(var j=0u;j<4u;j++){result.special[j]=exceptional[j];}
        results[group.x] = result;
    }
}
