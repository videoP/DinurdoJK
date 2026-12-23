
float3 moon_glow(float3 direction, float spread) {
    let offset = direction - sky.moon_direction;
    let angle2 = dot(offset, offset);
    let energy = sky.moon_surface * sky.moon_opposition * sky.moon_lit * (0.8 * DISC_RADIUS * DISC_RADIUS / 2.0) / (spread * spread);
    return energy * exp(angle2 / (spread * spread * -2.0));
}
