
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

float jiggle_effective_weight(SkinDraw draw, float weight, float coord) {
    if (abs(coord) < 2.0) {
        let bottom = draw.jiggle0.w;
        let top = draw.jiggle1.w;
        let lower = smoothstep(-0.70 + bottom, -0.15 + bottom, coord);
        var upper = 1.0;
        if (top < 0.0) {
            upper = 1.0 - smoothstep(0.65 + top, 1.0 + top, coord);
        }
        return weight * lower * upper;
    }
    return weight;
}

float3 model_to_world(SkinDraw draw, float3 model_position) {
    return float3(
        draw.origin.x + draw.axis0.x * model_position.x + draw.axis1.x * model_position.y + draw.axis2.x * model_position.z,
        draw.origin.y + draw.axis0.y * model_position.x + draw.axis1.y * model_position.y + draw.axis2.y * model_position.z,
        draw.origin.z + draw.axis0.z * model_position.x + draw.axis1.z * model_position.y + draw.axis2.z * model_position.z
    );
}
