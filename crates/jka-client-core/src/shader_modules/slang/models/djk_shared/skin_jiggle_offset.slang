
float3 jiggle_offset(SkinDraw draw, uint region) {
    switch (region) {
        case 0u: { return draw.jiggle0.xyz; }
        case 1u: { return draw.jiggle1.xyz; }
        case 2u: { return draw.jiggle2.xyz; }
        case 3u: { return draw.jiggle3.xyz; }
        case 4u: { return draw.jiggle4.xyz; }
        default: { return float3(0.0); }
    }
}

// Ghoul2GpuVertex::pack_jiggle_slope.
float3 jiggle_slope(uint packed_slope) {
    return float3(int3(uint3(packed_slope << 22u, packed_slope << 12u, packed_slope << 2u)) >> 22) / 511.0;
}

// Normal of a surface displaced by `offset` times a weight with this slope.
float3 jiggle_tilt(float3 normal, float3 offset, float3 slope) {
    let lean = dot(offset, normal) / max(1.0 + dot(offset, slope), 0.25);
    return normalize(normal - slope * lean);
}

float3 model_to_world(SkinDraw draw, float3 model_position) {
    return float3(
        draw.origin.x + draw.axis0.x * model_position.x + draw.axis1.x * model_position.y + draw.axis2.x * model_position.z,
        draw.origin.y + draw.axis0.y * model_position.x + draw.axis1.y * model_position.y + draw.axis2.y * model_position.z,
        draw.origin.z + draw.axis0.z * model_position.x + draw.axis1.z * model_position.y + draw.axis2.z * model_position.z
    );
}
