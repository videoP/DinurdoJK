// WP04 translated source fragment: crates/blue-water-gpu/src/crest_control.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



[[vk::binding(9, 2)]] StructuredBuffer<float4> jka_crest_bounds : register(t9, space2);

float jka_crest_scale(float4 wave, float4 motion, float mode) {
    return jka_crest_scale_from_bounds(jka_crest_bounds[0], motion.z,
        abs(wave.w * wave.z * motion.y), mode);
}


