
SunSky key_scalar_irradiance(float3 point_km) {
    if (clouds.key_light.w < 0.5) {
        return sun_sky_scalar_irradiance(point_km);
    }
    let moon = get_sun_and_sky_scalar_irradiance(air, transmittance_table, irradiance_table, linear_clamp, point_km, sky.moon_direction);
    var skylight = moon.skylight * sky.moon_scale + GRADE_FLOOR * sky.haze.z * PI2;
    if (sky.sun_active > 0.5) {
        skylight += get_sun_and_sky_scalar_irradiance(air, transmittance_table, irradiance_table, linear_clamp, point_km, sky.sun_direction).skylight * sky.diffuse_scale;
    }
    return make_SunSky(moon.sun * clouds.key_light.xyz, skylight);
}
