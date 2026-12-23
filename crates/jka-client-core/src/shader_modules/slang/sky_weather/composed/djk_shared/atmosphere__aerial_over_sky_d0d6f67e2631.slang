
float3 aerial_over_sky(float3 color, float2 uv) {
    let haze = aerial_layer(uv, 2u * uint(AERIAL_SLICES));
    return color * (1.0 - haze.a) + haze.rgb;
}
