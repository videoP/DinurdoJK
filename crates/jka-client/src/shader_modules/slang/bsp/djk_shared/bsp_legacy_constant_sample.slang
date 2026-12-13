

float4 legacy_constant_sample(float4 texel, float3 rgb, bool encoded_tint) {
if ((encoded_tint)) {
        let tint = floor(clamp(rgb, float3(0.0), float3(1.0)) * 255.0) / 255.0;
        return float4(legacy_rgb_decode(legacy_rgb_encode(texel.rgb) * tint), texel.a);
    }
    return texel;
}
