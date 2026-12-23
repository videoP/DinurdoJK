
float3 rt_trace_shadow_query(float3 origin, float3 direction_to_light, float max_distance, bool colored) {
    if (max_distance <= 0.25) { return float3(1.0); }
    RayQuery<RAY_FLAG_NONE> query;
    let ray_flags = select(colored, 0x200u, 0x204u);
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
            if (colored && material.tex_record.y != 0u) {
                throughput *= rt_candidate_glass_throughput(candidate);
                if (all(throughput < float3(0.001))) {
                    throughput = float3(0.0);
                    query.Abort();
                    break;
                }
            } else if (rt_alpha_candidate_blocks(candidate)) {
                query.CommitNonOpaqueTriangleHit();
                query.Abort();
            }
        }
    }
    let hit = query.CommittedStatus();
    return select(hit != COMMITTED_NOTHING, float3(0.0), throughput);
}

float3 rt_trace_shadow_throughput(float3 origin, float3 direction_to_light, float max_distance) {
    return rt_trace_shadow_query(origin, direction_to_light, max_distance, true);
}

float3 rt_local_shadow_rgb(PointLight light, float3 world_position, float3 normal) {

    let colored = (lighting_settings.feature_flags.z & 0x200u) != 0u;
    if (!ENABLE_LOCAL_SHADOWS || camera.render_flags.x != 0u || light.shadow.w < 0.5) { return float3(1.0); }
    let delta = light.position_radius.xyz - world_position;
    let distance_sq = dot(delta, delta);
    let radius = max(light.position_radius.w, 0.0);
    if (distance_sq <= 1e-8 || distance_sq >= radius * radius) { return float3(1.0); }
    let distance = sqrt(distance_sq);
    let direction = select(colored, delta / distance, delta * rsqrt(distance_sq));
    let ndotl = max(dot(normal, direction), 0.0);
    if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
        let scalar = q3map_light_scalar(light, distance, q3map_surface_angle(light, ndotl));
        if (!q3map_fast_contribution_visible(scalar)) { return float3(1.0); }
    } else if (ndotl <= 0.0 || light.color_intensity.a == 0.0) {
        return float3(1.0);
    }
    if (emitter_visibility(light, direction) <= 0.0) { return float3(1.0); }
    let surface_normal = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let oriented = select(dot(surface_normal, direction) >= 0.0, surface_normal, -surface_normal);
    let origin = world_position + oriented * min(0.5, distance * 0.25);
    let to_emitter = light.position_radius.xyz - origin;
    let remaining = length(to_emitter);
    if (remaining <= 0.5) { return float3(1.0); }
    
    let transmission = rt_trace_shadow_query(origin, to_emitter / remaining, remaining - 0.25, colored);
    if (!colored) {
        return transmission;
    }
    if ((lighting_settings.feature_flags.z & 0x400u) != 0u) {
        return select(any(transmission < float3(0.995)), float3(1.0, 0.05, 0.8), float3(1.0));
    }
    if ((lighting_settings.feature_flags.z & 0x800u) != 0u) {
        return float3(1.0) - transmission;
    }
    return transmission;
}
