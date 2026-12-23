
float3 dome_sky(float3 direction, bool from_sea, float shadow_length) {
    let origin = select(from_sea, sea_km(), camera_km());
    let along = held(direction, origin.y);

    return shoulder(scattered_along(origin, along, direction, shadow_length)) + night_floor(direction.y);
}
