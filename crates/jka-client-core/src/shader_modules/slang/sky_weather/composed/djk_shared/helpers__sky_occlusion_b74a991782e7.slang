
float sky_occlusion(WeatherSample weather, MediaSample media) {
    let profile = clamp(dot(weather.density * layer_bodies(), media.weight), 0.0, 1.0);
    return lerp(AMBIENT_FLOOR, 1.0, sqrt(1.0 - profile));
}
