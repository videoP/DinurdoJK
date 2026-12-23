
float sun_optical_depth(float3 position, float height, float3 surface_normal, float mip_level, float jitter, float2 pixel) {

    var toward_sun = make_OpticalDepth(0.5, 0.0);
    if (clouds.experiments.w < 0.5) {
        toward_sun = march_optical_depth(position, clouds.sun.xyz, int(clouds.secondary.x), mip_level, jitter);
    }
    var optical_depth = toward_sun.value;
    if (height < clouds.heights.z) {
        optical_depth += shadow_optical_depth(
            position,
            toward_sun.ray_distance,
            clouds.shadow_map.z * remap_clamped(dot(clouds.sun.xyz, surface_normal), 0.1, 0.0),
            jitter,
            pixel);
    }
    return optical_depth;
}

float3 cloud_debug_color(float3 position, float height, float mip_level, float jitter, float2 pixel) {
    let mode = int(clouds.experiments.x);
    if (mode == 1) { return float3(1.0); }
    if (mode == 2) {
        let tau = sun_optical_depth(position, height, normalize(position), mip_level, jitter, pixel);
        return float3(exp(-tau));
    }
    let world = planet_to_world(position);
    let cascade = faded_cascade_index(world, jitter);
    if (cascade < 0) { return float3(1.0, 0.0, 1.0); }
    if (mode == 3) {
        let palette = make_DjkArray_float3_4(float3(0.1, 1.0, 0.15), float3(0.15, 0.4, 1.0),
            float3(1.0, 0.8, 0.1), float3(0.8, 0.1, 1.0));
        return palette[cascade];
    }
    let uv = shadow_uv(world, cascade);
    if (any(uv < float2(0.0)) || any(uv > float2(1.0))) {
        return float3(1.0, 0.03, 0.0);
    }
    let radius = clouds.shadow_map.z * remap_clamped(dot(clouds.sun.xyz, normalize(position)), 0.1, 0.0);

    let border = (radius + 0.5) / clouds.shadow_map.y;
    if (any(uv < float2(border)) || any(uv > float2(1.0 - border))) {
        return float3(1.0, 0.4, 0.0);
    }
    return float3(0.03, 1.0, 0.1);
}
