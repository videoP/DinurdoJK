
float3 rt_trace_shadow_query(float3 origin, float3 direction_to_light, float max_distance, bool colored) {
    if (max_distance <= 0.25) { return float3(1.0); }
    RayQuery<RAY_FLAG_NONE> query;
    let ray_flags = 0x204u;
    RayDesc ray; ray.Origin=origin; ray.Direction=direction_to_light; ray.TMin=0.25; ray.TMax=max_distance;
    query.TraceRayInline(rt_shadow_scene, ray_flags, 0x03u, ray);
    var throughput = float3(1.0);
    while (true) {
        let has_candidate = query.Proceed();
        if (!has_candidate) { break; }
        if (query.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE) {
            RayIntersection candidate;
            candidate.instance_custom_data=query.CandidateInstanceID();
            candidate.geometry_index=query.CandidateGeometryIndex();
            candidate.primitive_index=query.CandidatePrimitiveIndex();
            candidate.barycentrics=query.CandidateTriangleBarycentrics();
            candidate.object_to_world=query.CandidateObjectToWorld3x4();
            let geometry = rt_alpha_geometries[candidate.instance_custom_data + candidate.geometry_index];
            let material = rt_alpha_materials[geometry.values.z];
            if (rt_alpha_candidate_blocks(candidate)) {
                query.CommitNonOpaqueTriangleHit();
                query.Abort();
            }
        }
    }
    let hit = query.CommittedStatus();
    return select(hit != COMMITTED_NOTHING, float3(0.0), throughput);
}

float3 rt_local_shadow_rgb(PointLight light, float3 world_position, float3 normal) {return float3(ray_traced_local_shadow_visibility(light,world_position,normal));}
