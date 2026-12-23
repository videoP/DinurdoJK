

float3 vanilla_wake_normal(float3 normal, float2 slope) {
if (all(slope == float2(0.0))) { return normal; }
    return normalize(normal + float3(slope.x, 0.0, slope.y) * sign(normal.y));
}
