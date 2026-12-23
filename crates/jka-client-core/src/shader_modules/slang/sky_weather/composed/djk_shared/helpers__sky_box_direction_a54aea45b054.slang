
float3 sky_box_direction(uint face, float p, float q) {
    switch (face) {
        case 0u: { return float3(1.0, -p, q);  break; }
        case 1u: { return float3(p, 1.0, q);  break; }
        case 2u: { return float3(-1.0, p, q);  break; }
        case 3u: { return float3(-p, -1.0, q);  break; }
        case 4u: { return float3(-q, -p, 1.0);  break; }
        default: { return float3(q, -p, -1.0);  break; }
    }
}
