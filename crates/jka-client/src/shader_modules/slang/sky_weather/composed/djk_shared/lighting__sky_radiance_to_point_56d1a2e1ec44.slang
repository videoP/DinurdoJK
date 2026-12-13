
SkyLight sky_radiance_to_point(float3 camera, float3 djk_point, float shadow_length_km) {
    let direction = normalize(djk_point - camera);
    var light = float3(0.0);
    var transmittance = float3(1.0);
    if (sky.sun_active > 0.5) {
        let s = get_sky_radiance_to_point(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            camera, djk_point, shadow_length_km, sky.sun_direction);
        light += lit(s, dot(direction, sky.sun_direction)) * sky.sun_scale;
        transmittance = s.transmittance;
    }
    if (sky.moon_active > 0.5) {
        let s = get_sky_radiance_to_point(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            camera, djk_point, 0.0, sky.moon_direction);
        light += lit(s, dot(direction, sky.moon_direction)) * sky.moon_scale;
        transmittance = s.transmittance;
    }
    if (sky.sun_active <= 0.5 && sky.moon_active <= 0.5) {
        transmittance = get_sky_radiance_to_point(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            camera, djk_point, 0.0, sky.sun_direction).transmittance;
    }
    let opacity = 1.0 - clamp(luminance(transmittance), 0.0, 1.0);
    return make_SkyLight(shoulder(light) + night_floor(direction.y) * opacity, transmittance);
}
