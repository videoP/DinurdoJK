// WP04 translated source fragment: vendor/blue-water-sea-and-sky/sky/shaders/aerial.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.






[[vk::binding(12, 1)]] StructuredBuffer<uint2> aerial_texels : register(t12, space1);

static const uint AERIAL_COLUMNS = 32u;
static const uint AERIAL_ROWS = 32u;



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
        half_value(packed.y >> 16u),
    );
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


AerialSample aerial_along(float2 uv, float distance) {
    let slices = uint(AERIAL_SLICES);
    let k = aerial_slice_of(distance);
    let near = uint(floor(k));
    let far = min(near + 1u, slices - 1u);
    let f = k - floor(k);
    let inscatter = lerp(aerial_layer(uv, near), aerial_layer(uv, far), f).rgb;
    let opacity = lerp(aerial_layer(uv, slices + near), aerial_layer(uv, slices + far), f).rgb;
    let share = aerial_near_share(distance);
    return AerialSample(inscatter * share, 1.0 - opacity * share);
}


float3 aerial_over_sky(float3 color, float2 uv) {
    let haze = aerial_layer(uv, 2u * uint(AERIAL_SLICES));
    return color * (1.0 - haze.a) + haze.rgb;
}


