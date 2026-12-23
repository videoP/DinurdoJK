

float3 wp_naval_ocean_water_body_subsurface_reflectance(float3 absorption, float3 scatter) {
    let ratio = scatter / max(absorption + scatter, float3(1e-6));
    let reflectance = ratio * (ratio * wp_naval_ocean_water_body_LEE_G1 + wp_naval_ocean_water_body_LEE_G0);
    return reflectance / (1.0 - reflectance * wp_naval_ocean_water_body_INTERNAL_RETURN);
}



float3 wp_naval_ocean_water_body_upwelling(float3 reflectance, float3 sun, float3 sun_irradiance, float3 sky, float lit) {
    let height = max(sun.y, 0.0);
    let sunlit = reflectance * sun_irradiance * (height * (1.0 - wp_naval_ocean_reflection_schlick(height)));
    return sunlit * lit + reflectance * sky * (1.0 - wp_naval_ocean_water_body_SKY_FRESNEL);
}


float3 wp_naval_ocean_water_body_column_transmittance(float3 absorption, float3 scatter, float column, float3 view) {
    let attenuation = absorption + scatter;
    return exp(-(attenuation * (column * (1.0 + abs(view.y) / wp_naval_ocean_water_body_MEAN_COSINE))));
}



float3 wp_naval_ocean_water_body_water_body(float3 scene, float3 deep, float3 through) {
    return (scene * through * wp_naval_ocean_water_body_SUBMERGED_LIGHT + deep * (1.0 - through)) / wp_naval_ocean_water_body_REFRACTION_SQUARED;
}
