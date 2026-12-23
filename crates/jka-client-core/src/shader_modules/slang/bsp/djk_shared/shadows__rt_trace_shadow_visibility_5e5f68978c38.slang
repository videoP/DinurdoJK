
float rt_trace_shadow_visibility(float3 origin, float3 direction_to_light, float max_distance) {
    return rt_trace_shadow_query(origin, direction_to_light, max_distance, false).x;
}

float ray_traced_local_shadow_visibility(PointLight light, float3 world_position, float3 normal) {

    if (!ENABLE_LOCAL_SHADOWS || camera.render_flags.x != 0u || light.shadow.w < 0.5) {
        return 1.0;
    }
    let delta = light.position_radius.xyz - world_position;
    let distance_squared = dot(delta, delta);
    let radius = max(light.position_radius.w, 0.0);
    if (distance_squared <= 1e-8 || distance_squared >= radius * radius) {
        return 1.0;
    }
    let direction = delta * rsqrt(distance_squared);

    let ndotl = max(dot(normal, direction), 0.0);
    if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
        let scalar = q3map_light_scalar(light, sqrt(distance_squared), q3map_surface_angle(light, ndotl));
        if (!q3map_fast_contribution_visible(scalar)) {
            return 1.0;
        }
    } else if (ndotl <= 0.0 || light.color_intensity.a == 0.0) {
        return 1.0;
    }
    if (emitter_visibility(light, direction) <= 0.0) {
        return 1.0;
    }
    return rt_trace_local_visibility(light, world_position, normal);
}

float rt_trace_local_visibility(PointLight light, float3 world_position, float3 normal) {
    let delta = light.position_radius.xyz - world_position;
    let distance_squared = dot(delta, delta);
    let radius = max(light.position_radius.w, 0.0);
    if (distance_squared <= 1e-8 || distance_squared >= radius * radius) { return 1.0; }
    let direction = delta * rsqrt(distance_squared);
    let surface_normal = normal * rsqrt(max(dot(normal, normal), 1e-12));
    let oriented_normal = select(dot(surface_normal, direction) >= 0.0, surface_normal, -surface_normal);

    let origin = world_position + oriented_normal * min(0.5, sqrt(distance_squared) * 0.25);
    let to_emitter = light.position_radius.xyz - origin;
    let distance = length(to_emitter);
    if (distance <= 0.5) {
        return 1.0;
    }
    return rt_trace_shadow_visibility(origin, to_emitter / distance, distance - 0.25);
}
