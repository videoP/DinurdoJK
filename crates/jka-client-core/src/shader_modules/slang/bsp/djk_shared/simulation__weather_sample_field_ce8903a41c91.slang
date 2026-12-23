
WeatherField weather_sample_field(Texture2D<float4> field, float3 world, float2 min_xz, float2 inverse_extent, float normal_y);

WeatherPuddle weather_puddle_shape(WeatherField field, float2 world_xz, float accumulation, float scatter_amount);

float2 weather_ripple_ring(float2 world_xz, float time_seconds, float2 uv_offset, float phase_offset, float cell_size);

float2 weather_capillary_gradient(float2 world_xz, float time_seconds, float2 wind, float rain_strength);

float2 weather_water_gradient(float2 world_xz, float time_seconds, float rain_strength, float2 wind, float detail);
