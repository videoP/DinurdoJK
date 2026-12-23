
float water_fresnel(float cosine) {
    return WATER_F0 + (1.0 - WATER_F0) * pow(1.0 - max(cosine, 1e-4), 5.0);
}


float3 sky_reflection(float3 direction, float roughness) {
    return wp_naval_ocean_sky_environment_env_radiance(sky_atlas, sky_sampler, sky_env, normalize(float3(direction.x, max(direction.y, 0.0), direction.z)), roughness);
}

float3 underside(float3 view, float3 normal, float3 pigment, float3 absorption, float3 sun_direction, float3 sun_color) {
    let incident = -view;
    let down = -normal;
    let refracted = refract(incident, down, WATER_IOR);
    let mirrored = wp_naval_ocean_underwater_ray_water_path_light(reflect(incident, down), 0.0, MIRRORED_DEEP, pigment, absorption, sun_direction, sun_color);
    let window = lerp(sky_reflection(refracted, 0.0) * WINDOW_GAIN, mirrored, water_fresnel(max(dot(refracted, normal), 0.0)));
    return select(dot(refracted, refracted) > 1e-6, window, mirrored);
}
