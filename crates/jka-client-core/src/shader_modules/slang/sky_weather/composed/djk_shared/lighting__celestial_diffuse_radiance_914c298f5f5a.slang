
float3 celestial_diffuse_radiance(float3 direction) {
    var result = moon_glow(direction, sky.bake_spread) * sky.discs.z;
    if (sky.milky_way > 0.0) {
        result += (milky_way(to_galactic(direction), sky.bake_level) + NIGHT_GLOW * sky.haze.z) * sky.milky_way;
    }
    return result * smoothstep(-0.02, 0.02, direction.y);
}

float3 dome(float3 direction) {
    return sky_radiance(direction, true) + transmittance_to_space(direction, true) * celestial_diffuse_radiance(direction);
}
