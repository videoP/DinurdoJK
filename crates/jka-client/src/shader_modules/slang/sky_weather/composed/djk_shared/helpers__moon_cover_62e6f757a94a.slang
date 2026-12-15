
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
    // Boost the solid disc, not the surrounding corona or the light it casts.
    // At low elevations the existing atmospheric transmittance can otherwise
    // make the disc almost indistinguishable from the forward-scattered sky.
    let low_sun = 1.0 - smoothstep(0.0, 0.25, sky.sun_direction.y);
    let disc_gain = lerp(1.6, 6.0, low_sun);
    return sky.sun_irradiance * ((limb * edge * disc_gain + corona) * SUN_DISC) * (1.0 - moon_cover(direction, sky.moon_direction, pixel));
}
