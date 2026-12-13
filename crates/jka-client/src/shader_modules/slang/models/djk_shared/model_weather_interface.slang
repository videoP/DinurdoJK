// Shared model family: model weather interface.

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
};

static const float WEATHER_NO_COVER = -1.0e19;
static const float WEATHER_PI = 3.14159265359;

struct WeatherField {
    float exposure;
    float flat_area;
    float basin;
};

static const float WEATHER_SHELTER_GAIN = 2.0;

struct WeatherPuddle {
    float coverage;
    float depth;
    float damp;
};

#ifndef DJK_ENABLE_MODEL_WET
#define DJK_ENABLE_MODEL_WET true
#endif
static const bool ENABLE_MODEL_WET = DJK_ENABLE_MODEL_WET;

static const float3 MODEL_WET_LUMA = float3(0.2126, 0.7152, 0.0722);
