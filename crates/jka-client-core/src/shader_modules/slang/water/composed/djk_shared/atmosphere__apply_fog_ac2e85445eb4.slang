


float3 apply_fog(float3 color, float3 world) {
    if (surface.fog.w < 0.5) {
        return color;
    }
    return lerp(color, wp_naval_aerial_aerial_apply(color, world), jka_water_sky_admission(world.xz));
}
