


struct wp_naval_ocean_water_properties_WaterArea {
    float4 shape;
    float4 absorption;
    float4 backscatter;
};struct wp_naval_ocean_water_properties_WaterField {
    float4 absorption;
    float4 backscatter;
    wp_naval_ocean_water_properties_WaterArea areas[12];
};struct wp_naval_ocean_water_properties_WaterOptics {
    float3 absorption;
    float3 backscatter;
};wp_naval_ocean_water_properties_WaterOptics wp_naval_ocean_water_properties_sample_water(wp_naval_ocean_water_properties_WaterField field, float2 xz, float3 fallback) {
    var wp_out = wp_naval_ocean_water_properties_WaterOptics(fallback, float3(0.00323, 0.00395, 0.00565));
    if (field.absorption.w < 0.5) { return wp_out; }
    wp_out = wp_naval_ocean_water_properties_WaterOptics(field.absorption.rgb, field.backscatter.rgb);
    for (var i = 0u; i < min(uint(field.backscatter.w), 12u); i++) {
        let area = field.areas[i];
        let p = (xz - area.shape.xy) * area.shape.zw;
        let share = (1.0 - smoothstep(0.15, 1.0, dot(p, p))) * area.absorption.w;
        wp_out.absorption = lerp(wp_out.absorption, area.absorption.rgb, share);
        wp_out.backscatter = lerp(wp_out.backscatter, area.backscatter.rgb, share);
    }
    return wp_out;
}
