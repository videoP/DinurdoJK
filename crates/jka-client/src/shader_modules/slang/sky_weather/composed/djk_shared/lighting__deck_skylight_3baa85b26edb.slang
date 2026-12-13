
float3 deck_skylight(float3 skylight, float3 sun, ColumnAbove column, float3 surface_normal) {
    let mu = max(dot(clouds.sun.xyz, surface_normal), 0.0);
    let diffused = 1.0 / (1.0 + SLAB_DIFFUSION * column.optical_depth);
    let beam = exp(-column.optical_depth / max(mu, 0.05));
    return max((skylight + sun * mu) * diffused - sun * mu * beam, float3(0.0));
}

float3 sky_light(SunSky irradiance, WeatherSample weather, MediaSample media, ColumnAbove column, float3 surface_normal) {
    let sky_gradient = dot(weather.height_fraction * 0.5 + 0.5, media.weight);
    var skylight = irradiance.skylight * (sky_gradient * sky_occlusion(weather, media));
    if (column.closed > 0.0) {
        skylight = lerp(skylight, deck_skylight(irradiance.skylight, irradiance.sun, column, surface_normal), column.closed);
    }
    return skylight;
}
