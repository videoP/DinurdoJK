// Mirrors lighting/world_fog.wgsl. The vertex row is interpolated before
// filtering the quantized TaystJK fog image (tr_image.cpp:1207-1266).
float local_fog_row(float3 world_position) {
    if (!ENABLE_LEGACY_FOG || surface_fog.color_depth.w <= 0.0 || surface_fog.flags.x > 0.5)
        return 0.0;
    float4 plane = surface_fog.plane;
    float eye = dot(plane.xyz, camera.camera_pos_time.xyz) + plane.w;
    float depth = dot(plane.xyz, world_position) + plane.w;
    if (eye < 0.0) {
        if (depth < 1.0) return 0.5;
        return 0.5 + 30.0 * depth / (depth - eye);
    }
    return depth >= 0.0 ? 30.5 : 0.5;
}

float openjk_local_fog_alpha(float forward_normalized, float row) {
    float2 xy = clamp(float2(forward_normalized * 32.0, row), float2(0.0), float2(255.0, 31.0));
    float2 base = floor(xy);
    float2 columns = min(base.xx + float2(0.0, 1.0), float2(255.0));
    float2 scales = saturate((base.yy + float2(-0.5, 0.5)) / 30.0);
    float4 indices = floor(saturate(columns.xyxy * (1.0 / 32.0) * scales.xxyy) * 255.0);
    float4 alpha = floor(sqrt(indices / 255.0) * 255.0) / 255.0;
    float2 rows = lerp(alpha.xz, alpha.yw, frac(xy.x));
    return lerp(rows.x, rows.y, frac(xy.y));
}
