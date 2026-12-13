
float3 ocean_environment(VertexOut input, float3 n, float3 view_dir, float ibl_roughness);

float3 ocean_dynamic_lighting(VertexOut input, float3 n, float3 view_dir, float3 albedo, float roughness);
