
struct WeatherSurfaceSettings {
    float4 amount_distance;
    float4 puddle;
    float4 occlusion_uv;
    uint4 occlusion_size;
    float4 look;
    float4 film_fade;
    float4 sun_direction;
    float4 sun_radiance;
    float4 wind;
    float4 wake_info;
    float4 wake_a[24];
    float4 wake_b[24];
    // rgb: hue of the water, w: how much of it (acid rain, else 0).
    float4 water_tint;
    // Flat snow: r_snowGlow, r_snowGlints, 0, units per metre. 0 without snow weather.
    float4 snow_look;
};

struct WeatherField {
    float exposure;
    float flat_area;
    float basin;
};

struct WeatherPuddle {
    float coverage;
    float depth;
    float damp;
};

struct WeatherSurfaceResponse {
    float wetness;
    float puddle;
    float depth;
    float rim;
    float runoff;
    float runoff_tilt;
    float3 water_normal;
};

struct WeatherCoatEnvironment {
    float3 radiance;
    float3 probe;
    float3 sky;
    float sky_share;
};
