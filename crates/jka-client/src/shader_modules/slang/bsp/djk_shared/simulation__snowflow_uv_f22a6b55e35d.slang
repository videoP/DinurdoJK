

float2 snowflow_uv(float2 world_xz) {
return frac(world_xz / surface_deformation.snowflow_params.z);
}


float snowflow_falloff(float2 world_xz) {
if ((surface_deformation.snowflow_header.y == 0u)) { return 0.0; }
    let centre = surface_deformation.snowflow_params.xy;
    let size = surface_deformation.snowflow_params.z;
    let d = abs(world_xz - centre) / (size * 0.5);
    return 1.0 - smoothstep(0.80, 0.96, max(d.x, d.y));
}


float4 snowflow_sample_uv(float2 uv) {
if ((surface_deformation.snowflow_header.x == 0u)) {
        return textureSampleLevel(snowflow_field_0, snowflow_field_sampler, uv, 0.0);
    }
    return textureSampleLevel(snowflow_field_1, snowflow_field_sampler, uv, 0.0);
}
