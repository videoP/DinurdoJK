

float4 legacy_additive_source(float4 source, float waveform, bool has_wave) {
if ((!has_wave)) {
        return source;
    }
    if ((waveform <= 0.0)) {
        return float4(float3(0.0), source.a);
    }
    
    
    
    let texel_linear = max(source.rgb / waveform, float3(0.0));
    let vertex_wave_byte = round(clamp(waveform, 0.0, 1.0) * 255.0) / 255.0;
    return float4(legacy_rgb_decode(legacy_rgb_encode(texel_linear) * vertex_wave_byte), source.a);
}


float4 encoded_world_output(float4 color) {
if ((LEGACY_WORLD_ENCODED_BLEND)) {
        return float4(legacy_rgb_encode(color.rgb), color.a);
    }
    return color;
}
