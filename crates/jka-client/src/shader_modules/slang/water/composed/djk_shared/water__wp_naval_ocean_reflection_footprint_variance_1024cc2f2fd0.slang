


float wp_naval_ocean_reflection_footprint_variance(float3 normal) {
    let slope = normal.xz / max(normal.y, 0.05);
    let across = (0.25 * ddx(slope));
    let down = (0.25 * ddy(slope));
    return min((dot(across, across) + dot(down, down)) * wp_naval_ocean_reflection_FOOTPRINT, wp_naval_ocean_reflection_FOOTPRINT_LIMIT);
}
