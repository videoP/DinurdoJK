
float3 sea(float3 direction, float3 sky_irradiance, float through) {
    let view = -direction;
    let fresnel = schlick(view.y);
    let toward = normalize(sky.light_direction);
    let beam = sky.light_color * (through * select(toward.y > 0.0, 1.0, 0.0));

    var color = dome(float3(direction.x, view.y, direction.z)) * fresnel;

    let down = beam * max(toward.y, 0.0) + sky_irradiance;
    color += down * WATER_BODY * ((1.0 - fresnel) / ((1.0 - WATER_F0) * naval_sky_common_PI));

    color += beam * (glitter(view, toward) * smoothstep(0.0, GLITTER_HORIZON, view.y));
    return color;
}

[[vk::binding(0, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> atlas;
