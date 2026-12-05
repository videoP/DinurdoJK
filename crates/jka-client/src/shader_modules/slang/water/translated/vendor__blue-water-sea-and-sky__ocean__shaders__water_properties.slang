// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/water_properties.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


struct WaterArea {
    float4 shape;
    float4 absorption;
    float4 backscatter;
};struct WaterField {
    float4 absorption;
    float4 backscatter;
    WaterArea areas[12];
};struct WaterOptics {
    float3 absorption;
    float3 backscatter;
};WaterOptics sample_water(WaterField field, float2 xz, float3 fallback) {
    var wp_out = WaterOptics(fallback, float3(0.00323, 0.00395, 0.00565));
    if (field.absorption.w < 0.5) { return wp_out; }
    wp_out = WaterOptics(field.absorption.rgb, field.backscatter.rgb);
    for (var i = 0u; i < min(uint(field.backscatter.w), 12u); i++) {
        let area = field.areas[i];
        let p = (xz - area.shape.xy) * area.shape.zw;
        let share = (1.0 - smoothstep(0.15, 1.0, dot(p, p))) * area.absorption.w;
        wp_out.absorption = lerp(wp_out.absorption, area.absorption.rgb, share);
        wp_out.backscatter = lerp(wp_out.backscatter, area.backscatter.rgb, share);
    }
    return wp_out;
}


float3 water_beam(WaterOptics optics) {
    return optics.absorption + optics.backscatter * 8.0;
}



float3 water_pigment(WaterOptics optics, float3 fallback, float3 pigment) {
    let old_scatter = float3(0.00323, 0.00395, 0.00565);
    let old_ratio = old_scatter / max(fallback + old_scatter, float3(1e-6));
    let ratio = optics.backscatter / max(optics.absorption + optics.backscatter, float3(1e-6));
    let old_r = old_ratio * (old_ratio * 0.125 + 0.089);
    let r = ratio * (ratio * 0.125 + 0.089);
    return pigment * (r / (1.0 - r * 1.7)) / max(old_r / (1.0 - old_r * 1.7), float3(1e-6));
}


