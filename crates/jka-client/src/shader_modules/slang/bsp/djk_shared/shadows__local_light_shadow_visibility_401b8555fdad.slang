
// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
float local_light_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
if (ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5) { return ray_traced_local_shadow_visibility(light, world_position, receiver_normal); }
    let stationary=sample_local_shadow_visibility(light,world_position,receiver_normal);
    if ((lighting_settings.baked_sun_debug_mode.w & 1u) == 0u) { return stationary; }
    return min(stationary,baked_local_moving_visibility(light,world_position,receiver_normal));
}
