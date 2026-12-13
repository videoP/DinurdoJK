

float3 sun_shadow_transmission(VertexOut input, float3 normal) {
if ((!ENABLE_CASCADED_SHADOWS)) { return float3(1.0); }
    let opaque_visibility = cascaded_shadow_visibility(input, normal);
    if ((opaque_visibility <= 0.0 || shadow_settings.params.w > 1.1 || (lighting_settings.feature_flags.z & 0x200u) == 0u)) {
        return float3(opaque_visibility);
    }
    let transmission = raster_sun_glass_throughput(input.world_position, normal);
    if (((lighting_settings.feature_flags.z & 0x400u) != 0u)) {
        return float3(opaque_visibility) * djk_select(float3(1.0), float3(1.0, 0.05, 0.8), any(transmission < float3(0.995)));
    }
    if (((lighting_settings.feature_flags.z & 0x800u) != 0u)) {
        return float3(opaque_visibility) * (float3(1.0) - transmission);
    }
    return float3(opaque_visibility) * transmission;
}
