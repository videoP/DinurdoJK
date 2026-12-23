
float4 shape_altering(float4 height_fraction, float4 bias) {
    let biased = pow(height_fraction, bias);
    let x = clamp(biased * 2.0 - 1.0, float4(-1.0), float4(1.0));
    return 1.0 - x * x;
}

WeatherSample sample_weather(float2 uv, float height, float mip_level, bool shadow) {
    WeatherSample weather = {};
    weather.height_fraction = remap_clamped4(float4(height), clouds.min_layer_heights, clouds.max_layer_heights);
    let texel = local_weather.SampleLevel(repeat_sampler, uv, mip_level);
    let local = pow(mul(clouds.channels, texel), clouds.weather_exponents);
    let height_scale = shape_altering(weather.height_fraction, clouds.shape_altering_biases);

    let factor = 1.0 - clouds.layer_coverages * height_scale;
    weather.density = remap_clamped4(
        lerp(local, float4(1.0), clouds.coverage_filter_widths),
        factor,
        factor + clouds.coverage_filter_widths);

    if (shadow) {
        weather.density *= clouds.shadow_layer_mask;
    }
    return weather;
}

struct MediaSample {
    float density;
    float4 weight;
    float scattering;
    float extinction;
};

float3 noise_position(float3 position) {
    let world = planet_to_world(position);
    let height = length(position) - clouds.sun.w;
    return float3(world.x - clouds.drift.x, height, world.z - clouds.drift.z);
}
