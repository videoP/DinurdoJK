
float4 baked_additive_vertex_gain(float4 color, float packed_rgb) {
    let packed = uint(round(packed_rgb));
    let authored = float3(float((packed >> 16u) & 255u),
        float((packed >> 8u) & 255u), float(packed & 255u)) / 255.0;

    let gain = color.rgb / max(authored, float3(1.0 / 255.0));
    return float4(clamp(gain, float3(0.0), float3(1.0)), color.a);
}

float4 snowflow_sample(float2 world_xz) {
    return snowflow_sample_uv(snowflow_uv(world_xz));
}

float3 snowflow_deformed_normal(float3 world_position, float3 base_normal) {
    let w = snowflow_falloff(world_position.xz);
    if (w <= 0.0) { return normalize(base_normal); }
    let step = surface_deformation.snowflow_params.w * 2.0;
    let a = snowflow_sample(world_position.xz + float2(step,0.0));
    let b = snowflow_sample(world_position.xz - float2(step,0.0));
    let c = snowflow_sample(world_position.xz + float2(0.0,step));
    let d = snowflow_sample(world_position.xz - float2(0.0,step));
    let gx = ((a.g-a.r) - (b.g-b.r)) / (2.0*step) * w;
    let gz = ((c.g-c.r) - (d.g-d.r)) / (2.0*step) * w;

    return normalize(base_normal + float3(-gx, 0.0, -gz));
}

float3 surface_deformation_vertex_normal(float3 position, float3 normal, uint material_word, uint instance_index, bool allow_shell) {
    if (!allow_shell || instance_index == 0u || surface_deformation.header.y != FOOTPRINT_MODE_3D ||
        !is_authored_snow(material_word) || normalize(normal).y <= 0.35) {
        return normalize(normal);
    }
    return snowflow_deformed_normal(position, normal);
}
