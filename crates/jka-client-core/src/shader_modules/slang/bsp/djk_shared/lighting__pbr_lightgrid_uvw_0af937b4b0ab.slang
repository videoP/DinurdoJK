

float3 pbr_lightgrid_uvw(float3 position, float3 origin, float3 inverse_size, float3 bounds) {
let grid = clamp((position - origin) * inverse_size, float3(0.0), max(bounds - float3(1.0), float3(0.0)));
    return (grid + float3(0.5)) / max(bounds, float3(1.0));
}


float3 pbr_lightgrid_direction(float3 encoded, float3 geometric_normal) {
let direction = encoded * 2.0 - float3(1.0);
    if ((dot(direction, direction) > 1e-5)) {
        let normalized = normalize(direction);
        if ((dot(normalized, geometric_normal) > 0.2)) { return normalized; }
    }
    return geometric_normal;
}
