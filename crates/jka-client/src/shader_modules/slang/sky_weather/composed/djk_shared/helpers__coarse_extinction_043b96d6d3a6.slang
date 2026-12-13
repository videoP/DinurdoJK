
float coarse_extinction(float3 position, float mip_level) {
    let weather = sample_weather(weather_uv(position), length(position) - clouds.sun.w, mip_level, false);
    let density = saturate4(weather.density * clouds.density_scales * layer_density(weather.height_fraction));
    return dot(density, float4(1.0)) * (clouds.medium.x + clouds.medium.y);
}
