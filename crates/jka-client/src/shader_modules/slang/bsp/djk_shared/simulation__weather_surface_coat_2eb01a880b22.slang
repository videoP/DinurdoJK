
float3 weather_surface_coat(VertexOut input, WeatherSurfaceResponse weather);

float3 weather_surface_debug(VertexOut input, WeatherSurfaceResponse weather, uint mode);

float weather_light_specular(float3 normal, float3 view_direction, float3 light_direction, WeatherSurfaceResponse weather);
