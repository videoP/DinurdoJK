




float jka_crest_jacobian(float3 strain) {
    return (1.0 + strain.x) * (1.0 + strain.y) - strain.z * strain.z;
}
float jka_crest_spilling_cue(float jacobian, float height_metres, float significant_height) {
    let high = smoothstep(0.0, 0.22, height_metres / max(significant_height, 0.1));
    return (1.0 - smoothstep(0.15, 0.7, jacobian)) * high;
}




[[vk::binding(9, 2)]] StructuredBuffer<float4> jka_crest_bounds : register(t9, space2);

float jka_crest_scale(float4 wave, float4 motion, float mode) {
    return jka_crest_scale_from_bounds(jka_crest_bounds[0], motion.z,
        abs(wave.w * wave.z * motion.y), mode);
}
