// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/water_body.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




static const float3 BACKSCATTER = float3(0.00323, 0.00395, 0.00565);
static const float LEE_G0 = 0.089;
static const float LEE_G1 = 0.125;
static const float INTERNAL_RETURN = 1.7;

static const float SKY_FRESNEL = 0.066;
static const float REFRACTION_SQUARED = 1.776889;

static const float MEAN_COSINE = 0.85;

static const float SUBMERGED_LIGHT = 0.97;


float3 subsurface_reflectance(float3 absorption, float3 scatter) {
    let ratio = scatter / max(absorption + scatter, float3(1e-6));
    let reflectance = ratio * (ratio * LEE_G1 + LEE_G0);
    return reflectance / (1.0 - reflectance * INTERNAL_RETURN);
}



float3 upwelling(float3 reflectance, float3 sun, float3 sun_irradiance, float3 sky, float lit) {
    let height = max(sun.y, 0.0);
    let sunlit = reflectance * sun_irradiance * (height * (1.0 - schlick(height)));
    return sunlit * lit + reflectance * sky * (1.0 - SKY_FRESNEL);
}


float3 column_transmittance(float3 absorption, float3 scatter, float column, float3 view) {
    let attenuation = absorption + scatter;
    return exp(-(attenuation * (column * (1.0 + abs(view.y) / MEAN_COSINE))));
}



float3 water_body(float3 scene, float3 deep, float3 through) {
    return (scene * through * SUBMERGED_LIGHT + deep * (1.0 - through)) / REFRACTION_SQUARED;
}


