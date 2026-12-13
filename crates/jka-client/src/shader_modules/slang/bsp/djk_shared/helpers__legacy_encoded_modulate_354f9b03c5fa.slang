

float4 legacy_encoded_modulate(float4 encoded_texel, float4 stage) {
let rgb = encoded_texel.rgb * clamp(stage.rgb, float3(0.0), float3(1.0));
    return float4(legacy_rgb_decode(rgb), encoded_texel.a * stage.a);
}


float4 base_texel_linear(float4 texel) {
if ((encoded_modulation_stage())) {
        return float4(legacy_rgb_decode(texel.rgb), texel.a);
    }
    return texel;
}


float3 legacy_rgb_encode(float3 value) {
let v = max(value, float3(0.0));
    return djk_select(1.055 * pow(v, float3(1.0 / 2.4)) - float3(0.055),
                  12.92 * v, v <= float3(0.0031308));
}


float3 legacy_rgb_decode(float3 value) {
let v = max(value, float3(0.0));
    return djk_select(pow((v + float3(0.055)) / 1.055, float3(2.4)),
                  v / 12.92, v <= float3(0.04045));
}
