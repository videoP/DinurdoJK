// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
float local_light_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
if (ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5) { return ray_traced_local_shadow_visibility(light, world_position, receiver_normal); }
    let stationary=sample_local_shadow_visibility(light,world_position,receiver_normal);
    if ((lighting_settings.baked_sun_debug_mode.w & 1u) == 0u) { return stationary; }
    return min(stationary,baked_local_moving_visibility(light,world_position,receiver_normal));
}
float3 local_light_shadow_rgb(PointLight light, float3 world_position, float3 receiver_normal) {
if (ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5) { return rt_local_shadow_rgb(light, world_position, receiver_normal); }
    let opaque_visibility = local_light_shadow_visibility(light, world_position, receiver_normal);
    if (opaque_visibility <= 0.0) { return float3(0.0); }
    let transmission = raster_glass_throughput(light, world_position);
    if ((lighting_settings.feature_flags.z & 0x400u) != 0u) {
        return select(any(transmission < float3(0.995)), float3(1.0, 0.05, 0.8), float3(1.0)) * opaque_visibility;
    }
    if ((lighting_settings.feature_flags.z & 0x800u) != 0u) {
        return (float3(1.0) - transmission) * opaque_visibility;
    }
    return float3(opaque_visibility) * transmission;
}
float3 sun_shadow_transmission(VertexOut input, float3 normal) {
    if (!ENABLE_CASCADED_SHADOWS) { return float3(1.0); }
    let opaque_visibility = cascaded_shadow_visibility(input, normal);
    if (opaque_visibility <= 0.0 || shadow_settings.params.w > 1.5 || (lighting_settings.feature_flags.z & 0x200u) == 0u) {
        return float3(opaque_visibility);
    }
    let transmission = raster_sun_glass_throughput(input.world_position, normal);
    if ((lighting_settings.feature_flags.z & 0x400u) != 0u) {
        return float3(opaque_visibility) * select(any(transmission < float3(0.995)), float3(1.0, 0.05, 0.8), float3(1.0));
    }
    if ((lighting_settings.feature_flags.z & 0x800u) != 0u) {
        return float3(opaque_visibility) * (float3(1.0) - transmission);
    }
    return float3(opaque_visibility) * transmission;
}
