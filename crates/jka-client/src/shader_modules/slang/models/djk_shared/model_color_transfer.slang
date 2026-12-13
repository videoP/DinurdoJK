
float3 legacy_effect_encode(float3 color) {
    let c = max(color, float3(0.0));
    return select(c <= float3(0.0031308), c * 12.92, 1.055 * pow(c, float3(1.0/2.4)) - 0.055);
}

float3 legacy_effect_decode(float3 color) {
    let c = max(color, float3(0.0));
    return select(c <= float3(0.04045), c/12.92, pow((c + 0.055)/1.055, float3(2.4)));
}
