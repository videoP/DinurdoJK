
SunSky clouds_sun_sky_irradiance(float3 position, float height, FrameLight light) {
    if (clouds.switches.w > 0.5) {
        return key_scalar_irradiance(position * METER_TO_KM);
    }
    let alpha = remap_clamped(height, clouds.heights.x, clouds.heights.y);
    return make_SunSky(lerp(light.lowest.sun, light.highest.sun, alpha), lerp(light.lowest.skylight, light.highest.skylight, alpha));
}
