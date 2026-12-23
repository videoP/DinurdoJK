
float3 clustered_dynamic_light_pbr(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface);

float3 evaluate_clustered_pbr_value(PbrSurface surface, float3 h, float3 l, float3 albedo, float3 radiance, float ndotl, bool already_baked);
