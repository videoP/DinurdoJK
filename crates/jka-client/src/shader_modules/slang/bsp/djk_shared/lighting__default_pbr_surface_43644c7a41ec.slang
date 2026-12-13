
PbrSurface default_pbr_surface(VertexOut input, float3 albedo, WeatherSurfaceResponse weather);

PbrSurface evaluate_pbr_surface(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame);

PbrSurface pbr_surface_for_path(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface);

float3 reflection_probe_specular(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface, float3 lighting);

float3 rend2_baked_color(float3 albedo, float3 illumination, float3 diffuse_factor, float3 specular, bool legacy);

float3 rend2_baked_light_factors(float geometric_ndotl, float mapped_ndotl);

float rend2_baked_specular_lobe(float roughness, float nh, float nv, float nl);

StaticPbrLighting static_baked_pbr(VertexOut input, float3 albedo, float2 uv, float3 lightmap_color, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface);

StaticPbrLighting evaluate_baked_pbr_value(StaticPbrLighting initial, PbrSurface surface, float3 l, float3 lightmap_color, float deluxe_specular_scale, bool enable_specular, bool legacy);

float3 clustered_dynamic_light_pbr(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface);

float3 evaluate_clustered_pbr_value(PbrSurface surface, float3 h, float3 l, float3 albedo, float3 radiance, float ndotl, bool already_baked);
