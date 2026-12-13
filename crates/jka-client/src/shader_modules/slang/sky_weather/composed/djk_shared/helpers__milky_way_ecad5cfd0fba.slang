
float3 milky_way(float3 g, float level) {
    let at = float2(atan2(g.y, g.x) / (2.0 * naval_sky_common_PI) + 0.5, g.z * 0.5 + 0.5);
    let encoded = milky_way_map.SampleLevel(milky_way_sampler, at, level).rgb;
    return encoded * encoded * MILKY_WAY_ENCODING;
}

float3 to_galactic(float3 direction) {
    return float3(dot(sky.galactic_x, direction), dot(sky.galactic_y, direction), dot(sky.galactic_z, direction));
}
