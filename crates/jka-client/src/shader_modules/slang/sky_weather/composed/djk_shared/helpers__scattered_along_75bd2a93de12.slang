
float3 scattered_along(float3 origin, float3 direction, float3 phase_direction, float shadow_length) {
    var light = float3(0.0);
    if (sky.sun_active > 0.5) {
        let s = get_sky_radiance(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            origin, direction, shadow_length, sky.sun_direction);
        light += lit(s, dot(phase_direction, sky.sun_direction)) * sky.sun_scale;
    }
    if (sky.moon_active > 0.5) {
        let s = get_sky_radiance(
            air, transmittance_table, scattering_table, single_mie_table, higher_order_table, linear_clamp,
            origin, direction, 0.0, sky.moon_direction);
        light += lit(s, dot(phase_direction, sky.moon_direction)) * sky.moon_scale;
    }
    return light;
}
