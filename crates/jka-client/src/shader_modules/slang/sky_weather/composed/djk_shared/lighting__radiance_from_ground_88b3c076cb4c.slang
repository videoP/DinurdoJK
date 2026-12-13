
float3 radiance_from_ground(float3 position, float3 surface_normal, WeatherSample weather, float mip_level, float jitter, FrameLight light) {
    var optical_depth = 0.0;
    let iterations = int(clouds.secondary.y);
    if (iterations > 0) {
        optical_depth = march_optical_depth(position, -surface_normal, iterations, mip_level, jitter).value;
    } else {
        let extinction = saturate4(weather.density * clouds.density_scales * layer_density(weather.height_fraction)) * (clouds.medium.x + clouds.medium.y);
        let below = weather.height_fraction * (clouds.max_layer_heights - clouds.min_layer_heights);
        optical_depth = GROUND_FILL * dot(extinction, below);
    }
    let ground_albedo = 0.3;
    let ground_irradiance = light.ground.skylight + (1.0 - clouds.medium.z) * light.ground.sun;
    let bounced = ground_albedo * RECIPROCAL_PI * ground_irradiance;
    return bounced * exp(-optical_depth);
}
