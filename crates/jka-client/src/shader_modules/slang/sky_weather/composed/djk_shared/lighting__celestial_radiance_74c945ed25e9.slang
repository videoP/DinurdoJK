
float3 celestial_radiance(float3 direction) {
    let pixel = pixel_along(direction);
    var result = sun_disc(direction, pixel) + moon_disc(direction, pixel);
    if (sky.night > 0.0 && direction.y > sky.star_horizon) {
        let galactic = to_galactic(direction);
        let s = stars(galactic, direction, pixel);

        result += (s + (milky_way(galactic, 0.0) + NIGHT_GLOW * sky.haze.z) * sky.milky_way) * (1.0 - moon_cover(direction, sky.moon_direction, pixel));
    }
    return result;
}
