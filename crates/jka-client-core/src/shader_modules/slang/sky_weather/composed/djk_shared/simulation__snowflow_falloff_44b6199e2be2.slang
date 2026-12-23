
float snowflow_falloff(float2 world_xz) {
    if (surface_deformation.snowflow_header.y == 0u) { return 0.0; }
    let centre = surface_deformation.snowflow_params.xy;
    let size = surface_deformation.snowflow_params.z;
    let d = abs(world_xz - centre) / (size * 0.5);
    return 1.0 - smoothstep(0.80, 0.96, max(d.x, d.y));
}

float2 snowflow_uv(float2 world_xz) {
    return frac(world_xz / surface_deformation.snowflow_params.z);
}
