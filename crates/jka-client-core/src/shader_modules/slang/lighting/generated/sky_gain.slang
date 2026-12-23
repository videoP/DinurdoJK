// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
float3 vanilla_sky_gain(float3 _normal, float3 toward_sun, float sky_open, float strength, bool isolate, float4 calibration) {
    let calibrated = sky_gain_calibrated(float3(0.03), float3(1.0),
        clamp(toward_sun.y, -1.0, 1.0), calibration);
    let authored_share = select(isolate, sky_transport_daylight_share(float2(clamp(sky_open, 0.0, 1.0), 0.0)), 1.0);
    return lerp(float3(1.0), calibrated, clamp(strength * authored_share, 0.0, 1.0));
}

float sky_transport_daylight_share(float2 response) {
    return smoothstep(0.01, 0.08, max(response.x + response.y, 0.0));
}

float3 sky_gain_calibrated(float3 full, float3 neutral, float now_y, float4 params) {
    let mode = uint(params.x + 0.5);
    if (mode == 0u) { return full; }
    let day_t = clamp((now_y + 0.10) / 0.30, 0.0, 1.0);
    let day = day_t * day_t * (3.0 - 2.0 * day_t);
    if (mode == 1u) { return lerp(full, neutral, day); }
    
    if (params.z < 0.5) { return neutral; }
    let ref_t = clamp((params.y + 0.10) / 0.30, 0.0, 1.0);
    let ref_day = ref_t * ref_t * (3.0 - 2.0 * ref_t);
    let ratio = clamp(lerp(0.10, 1.0, day) / lerp(0.10, 1.0, ref_day), 0.15, 2.0);
    
    let tint = full / (params.w > 0.5 ? 0.03 : max(dot(full, float3(0.2126, 0.7152, 0.0722)), 1e-4));
    return min(neutral * ratio * lerp(tint, float3(1.0), day), float3(4.0));
}
