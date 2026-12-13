
float half_value(uint bits) {
    let exponent = (bits >> 10u) & 0x1fu;
    if (exponent == 0u) {
        return 0.0;
    }
    return asfloat(((bits & 0x8000u) << 16u) | ((exponent + 112u) << 23u) | ((bits & 0x3ffu) << 13u));
}

float4 aerial_texel(uint x, uint y, uint layer) {
    let packed = aerial_texels[x + AERIAL_COLUMNS * (y + AERIAL_ROWS * layer)];
    return float4(
        half_value(packed.x & 0xffffu),
        half_value(packed.x >> 16u),
        half_value(packed.y & 0xffffu),
        half_value(packed.y >> 16u));
}

float4 aerial_layer(float2 uv, uint layer) {
    let size = float2(float(AERIAL_COLUMNS), float(AERIAL_ROWS));
    let at = clamp(clamp(uv, float2(0.0), float2(1.0)) * size - 0.5, float2(0.0), size - 1.0);
    let low = uint2(floor(at));
    let high = min(low + 1u, uint2(AERIAL_COLUMNS - 1u, AERIAL_ROWS - 1u));
    let f = at - floor(at);
    let top = lerp(aerial_texel(low.x, low.y, layer), aerial_texel(high.x, low.y, layer), f.x);
    let bottom = lerp(aerial_texel(low.x, high.y, layer), aerial_texel(high.x, high.y, layer), f.x);
    return lerp(top, bottom, f.y);
}
