

float wp_naval_ocean_reflection_schlick(float cosine) {
    return wp_naval_ocean_reflection_WATER_F0 + (1.0 - wp_naval_ocean_reflection_WATER_F0) * pow(1.0 - clamp(cosine, 1e-4, 1.0), 5.0);
}

float wp_naval_ocean_reflection_along_wind_share(float wind_speed) {
    let u = max(wind_speed, 0.0);
    let along = u * wp_naval_ocean_reflection_COX_MUNK_ALONG;
    let across = u * wp_naval_ocean_reflection_COX_MUNK_ACROSS + wp_naval_ocean_reflection_COX_MUNK_ACROSS_CALM;
    return along / (along + across);
}
