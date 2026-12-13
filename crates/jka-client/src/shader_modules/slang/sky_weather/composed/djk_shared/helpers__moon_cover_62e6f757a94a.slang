
float moon_cover(float3 direction, float3 moon, float pixel) {
    let offset = direction - moon;
    return smoothstep(-pixel * EDGE_PX, pixel * EDGE_PX, -(sqrt(dot(offset, offset)) - DISC_RADIUS * sky.discs.y));
}

float3 sun_disc(float3 direction, float pixel) {

    let radius = DISC_RADIUS * sky.discs.x;
    let corona_width = CORONA_WIDTH * sky.discs.x;
    let reach = radius + corona_width * 9.0;
    let offset = direction - sky.sun_direction;
    let angle2 = dot(offset, offset);
    if (angle2 >= reach * reach) {
        return float3(0.0);
    }
    let angle = sqrt(angle2);
    let r = min(angle / radius, 1.0);
    let mu = sqrt(1.0 - r * r);
    let limb = float3(1.0) - SUN_LIMB * (1.0 - mu);
    let edge = smoothstep(-pixel * EDGE_PX, pixel * EDGE_PX, -(angle - radius));
    let corona = exp(max(angle - radius, 0.0) / -corona_width) * CORONA;
    return sky.sun_irradiance * ((limb * edge + corona) * SUN_DISC) * (1.0 - moon_cover(direction, sky.moon_direction, pixel));
}
