// Same quad layout as weather/field/detail.rs.
float2 weather_scores(float4 t) {
    if (t.z >= 0.0) return t.zw;
    uint packed = uint(t.w);
    return float2(packed & 4095u, packed >> 12u) / 4095.0;
}

float4 weather_quad(Texture2D<float4> field, uint code, uint2 cell, uint side, uint width) {
    uint offset = (code >> 2u) + (cell.y / 2u) * (side / 2u) + cell.x / 2u;
    uint stride = max(width / 2u, 1u);
    return field.Load(int3(offset % stride, offset / stride, 1));
}

float2 weather_column(Texture2D<float4> field, float4 t, float2 p, uint width) {
    float top = t.x;
    float scale = 1.0;
    if (t.z < 0.0) {
        uint code = uint(-t.z) - 1u;
        uint side = 2u << (code & 3u);
        uint2 subcell = uint2(frac(p) * float(side));
        uint lane = (subcell.y & 1u) * 2u + (subcell.x & 1u);
        top = weather_quad(field, code, subcell, side, width)[lane];
        scale /= float(side);
    }
    return float2(top, scale);
}
