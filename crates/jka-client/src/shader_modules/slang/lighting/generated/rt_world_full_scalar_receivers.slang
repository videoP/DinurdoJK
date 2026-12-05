// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
float local_light_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
if (ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5) { return ray_traced_local_shadow_visibility(light, world_position, receiver_normal); }
    let stationary=sample_local_shadow_visibility(light,world_position,receiver_normal);
    if ((lighting_settings.baked_sun_debug_mode.w & 1u) == 0u) { return stationary; }
    return min(stationary,baked_local_moving_visibility(light,world_position,receiver_normal));
}
float3 local_light_shadow_rgb(PointLight light, float3 world_position, float3 receiver_normal) {
if (ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5) { return rt_local_shadow_rgb(light, world_position, receiver_normal); }return float3(local_light_shadow_visibility(light,world_position,receiver_normal));}
float3 sun_shadow_transmission(VertexOut input, float3 normal) {if (!ENABLE_CASCADED_SHADOWS) {return float3(1.0);}return float3(cascaded_shadow_visibility(input,normal));}
