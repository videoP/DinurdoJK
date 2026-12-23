
float3 flash_airlight(float3 direction) {
    let to_flash = sky.lightning_position - sky.camera_position;
    let reach = max(length(to_flash), 1.0);
    let along = dot(to_flash, direction);
    let offset = max(length(to_flash - direction * along), FLASH_CORE);

    let path = (0.5 * naval_sky_common_PI + atan(along / offset)) / offset;
    let nu = dot(to_flash / reach, direction);
    let height = max(sky.camera_position.y + direction.y * max(along, 0.0), 0.0);

    let scattering = air.rayleigh_scattering * (exp(-height / RAYLEIGH_HEIGHT_M) * rayleigh_phase_function(nu))
        + air.mie_scattering * (exp(-height / MIE_HEIGHT_M) * aerosol_phase(nu));
    let depth = (air.rayleigh_scattering + air.mie_extinction + air.absorption_extinction) * (reach * 0.001);
    return FLASH_TINT * (sky.lightning_intensity * 1e6 * path * 0.001) * scattering * exp(-depth);
}
