

float3 wp_naval_ocean_water_properties_water_beam(wp_naval_ocean_water_properties_WaterOptics optics) {
    return optics.absorption + optics.backscatter * 8.0;
}



float3 wp_naval_ocean_water_properties_water_pigment(wp_naval_ocean_water_properties_WaterOptics optics, float3 fallback, float3 pigment) {
    let old_scatter = float3(0.00323, 0.00395, 0.00565);
    let old_ratio = old_scatter / max(fallback + old_scatter, float3(1e-6));
    let ratio = optics.backscatter / max(optics.absorption + optics.backscatter, float3(1e-6));
    let old_r = old_ratio * (old_ratio * 0.125 + 0.089);
    let r = ratio * (ratio * 0.125 + 0.089);
    return pigment * (r / (1.0 - r * 1.7)) / max(old_r / (1.0 - old_r * 1.7), float3(1e-6));
}







static const float wp_naval_ocean_underwater_ray_REFRACTION = 1.333;
