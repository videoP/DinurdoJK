
SunSky sun_sky_scalar_irradiance(float3 point_km) {
    let s = get_sun_and_sky_scalar_irradiance(
        air, transmittance_table, irradiance_table, linear_clamp, point_km, sky.sun_direction);
    return make_SunSky(s.sun * sky.direct_scale, s.skylight * sky.diffuse_scale + GRADE_FLOOR * sky.haze.z * (2.0 * naval_sky_common_PI));
}
