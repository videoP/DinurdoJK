
float weather_mip_level(float distance, float slant, float pixel_angle) {
    let footprint = distance * pixel_angle / max(slant, 0.05);

    let delta = footprint * clouds.repeats.x * clouds.screen.y * 4.0;
    let delta_max_sqr = delta * delta * 0.1;
    return max(0.0, 0.5 * log2(max(1.0, delta_max_sqr)));
}
