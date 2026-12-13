
float3 planet_to_world(float3 planet) {
    return float3(planet.x + clouds.camera.x, planet.y - clouds.sun.w, planet.z + clouds.camera.z);
}

float2 weather_uv(float3 position) {
    let world = planet_to_world(position);
    return (world.xz - clouds.drift.xz) * clouds.repeats.x;
}

struct WeatherSample {
    float4 height_fraction;
    float4 density;
};

float4 saturate4(float4 x) {
    return clamp(x, float4(0.0), float4(1.0));
}

float4 remap_clamped4(float4 x, float4 min1, float4 max1) {
    let width = max1 - min1;
    return saturate4((x - min1) / select(abs(width) < float4(1e-7), float4(1e-7), width));
}
