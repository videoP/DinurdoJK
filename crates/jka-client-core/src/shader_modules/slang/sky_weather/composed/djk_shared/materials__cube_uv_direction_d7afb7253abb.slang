
float3 cube_uv_direction(float2 uv_in, float face) {
    let uv = uv_in * 2.0 - 1.0;
    if (face == 0.0) {
        return float3(1.0, uv.y, uv.x);
    } else if (face == 1.0) {
        return float3(-uv.x, 1.0, -uv.y);
    } else if (face == 2.0) {
        return float3(-uv.x, uv.y, 1.0);
    } else if (face == 3.0) {
        return float3(-1.0, uv.y, -uv.x);
    } else if (face == 4.0) {
        return float3(-uv.x, -1.0, uv.y);
    }
    return float3(uv.x, uv.y, -1.0);
}
