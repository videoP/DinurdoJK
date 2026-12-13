
struct wp_naval_ocean_wake_HullShelter {
    float3 irradiance;
    float sky_share;
    float3 side_radiance;
    float mirrored;
};wp_naval_ocean_wake_HullShelter wp_naval_ocean_wake_shelter_light(float4 shelter, float3 irradiance, float3 sun_irradiance, float3 sun) {
    let hidden = shelter.x;
    let outward = float3(shelter.z, 0.0, shelter.w);
    let sunlit = sun_irradiance * (max(dot(outward, sun), 0.0) * smoothstep(-0.1, 0.05, sun.y) * wp_naval_ocean_wake_SIDE_SUN);
    let side = (irradiance * wp_naval_ocean_wake_SIDE_SKY + sunlit) * wp_naval_ocean_wake_HULL_ALBEDO;
    return wp_naval_ocean_wake_HullShelter(lerp(irradiance, side, hidden), 1.0 - hidden * (1.0 - wp_naval_ocean_wake_HULL_ALBEDO * wp_naval_ocean_wake_SIDE_SKY), side / wp_naval_ocean_wake_PI, shelter.y);
}


float3 wp_naval_ocean_wake_shelter_reflect(wp_naval_ocean_wake_HullShelter contact, float3 sky) {
    return lerp(sky, min(sky, contact.side_radiance), contact.mirrored);
}




float wp_naval_ocean_wake_wake_height(float2 xz) {
    return wp_naval_ocean_wake_wake_field(xz).x + wp_naval_ocean_wake_bow_waves(xz.x, xz.y, true).height;
}

struct wp_naval_ocean_wake_WakeSurface {
    float3 normal;
    float foam;
    float bubbles;
    float slick;
    float young;
    float variance;
};wp_naval_ocean_wake_WakeSurface wp_naval_ocean_wake_wake_surface(float2 xz, float3 world, float footprint) {
    let field = wp_naval_ocean_wake_wake_field(xz);
    let base = normalize(float3(-field.y, 1.0, -field.z));
    let bow = wp_naval_ocean_wake_bow_waves(xz.x, xz.y, false);
    let normal = normalize(float3(base.x - bow.slope.x * base.y, base.y, base.z - bow.slope.y * base.y));
    let trail = wp_naval_ocean_wake_trail_read(xz, footprint);
    let fresh = max(max(max(field.w, 0.0), wp_naval_ocean_wake_torpedo_foam(xz)), wp_naval_ocean_wake_hull_foam(xz.x, xz.y, world));
    let other = max(fresh, bow.foam);
    
    
    let young = select(trail.foam > other, trail.young, select(bow.foam > fresh, bow.young, 1.0));
    return wp_naval_ocean_wake_WakeSurface(normal, max(other, trail.foam), max(trail.bubbles, bow.bubbles), trail.slick, young, bow.variance);
}
