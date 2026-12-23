
FrameLight frame_light(float3 camera) {
    let up = normalize(camera);

    let radii = clouds.sun.w + max(clouds.heights.xy, float2(0.0));
    return make_FrameLight(
        key_scalar_irradiance(camera * METER_TO_KM),
        key_scalar_irradiance(up * radii.x * METER_TO_KM),
        key_scalar_irradiance(up * radii.y * METER_TO_KM));
}
