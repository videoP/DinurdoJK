

float wp_naval_ocean_foam_foam_blur(float2 uv) {
    let across = length((0.50 * ddx(uv))) * wp_naval_ocean_foam_FOAM_TEXELS;
    let down = length((0.50 * ddy(uv))) * wp_naval_ocean_foam_FOAM_TEXELS;
    let minor = min(across, down);
    let major = max(across, down);
    let resolved = max(minor, major / wp_naval_ocean_foam_FOAM_ANISOTROPY);
    let averaged = sqrt(max(minor, wp_naval_ocean_foam_FOAM_BLUR_START) * major);
    return smoothstep(wp_naval_ocean_foam_FOAM_BLUR_START, wp_naval_ocean_foam_FOAM_BLUR_END, max(resolved, averaged));
}

struct wp_naval_ocean_foam_FoamFootprint {
    float size;
    float along;
    float across;
};wp_naval_ocean_foam_FoamFootprint wp_naval_ocean_foam_foam_footprint(float2 xz) {
    let across = length((0.50 * ddx(xz)));
    let down = length((0.50 * ddy(xz)));
    return wp_naval_ocean_foam_FoamFootprint(max(min(across, down), max(across, down) / 4.0), max(across, down), min(across, down));
}

struct wp_naval_ocean_foam_FoamPatterns {
    float4 pattern;
    float blur;
    float streaks;
    float streaks_blur;
    float lines;
    float gather;
    float4 coarse;
    float coarse_blur;
    float churn_sunward;
};wp_naval_ocean_foam_FoamPatterns wp_naval_ocean_foam_foam_patterns(Texture2D<float4> map, SamplerState map_sampler, float streak_mean, float2 xz, float wind, float stretch, float3 sun) {
    let uv = wp_naval_ocean_foam_foam_layout(xz, wind, stretch, wp_naval_ocean_foam_FOAM_TILE);
    let streak_uv = wp_naval_ocean_foam_foam_layout(xz, wind, stretch * wp_naval_ocean_foam_STREAK_STRETCH, wp_naval_ocean_foam_FOAM_TILE * wp_naval_ocean_foam_STREAK_SCALE);
    let along = float2(cos(wind), sin(wind));
    let cell = xz / wp_naval_ocean_foam_BAND_WARP_CELL;
    let bands_at = xz + along * ((wp_naval_ocean_noise_value_noise(cell, 1u) - 0.5) * (2.0 * wp_naval_ocean_foam_BAND_WARP_ALONG))
        + float2(-along.y, along.x) * ((wp_naval_ocean_noise_value_noise(cell, 2u) - 0.5) * (2.0 * wp_naval_ocean_foam_BAND_WARP_ACROSS));
    let near_uv = wp_naval_ocean_foam_foam_layout(bands_at, wind, stretch * wp_naval_ocean_foam_BAND_STRETCH, wp_naval_ocean_foam_FOAM_TILE * wp_naval_ocean_foam_BAND_NEAR);
    let far_uv = wp_naval_ocean_foam_foam_layout(bands_at, wind, stretch * wp_naval_ocean_foam_BAND_STRETCH, wp_naval_ocean_foam_FOAM_TILE * wp_naval_ocean_foam_BAND_FAR);
    let near_bands = wp_sample_bias(map, map_sampler, near_uv, -1.0);
    let far_bands = wp_sample_bias(map, map_sampler, far_uv, -1.0);
    let coarse_blur = wp_naval_ocean_foam_foam_blur(near_uv);
    let churn_uv = uv + wp_naval_ocean_foam_sunward(sun, wind, stretch, wp_naval_ocean_foam_EMBOSS_METRES, wp_naval_ocean_foam_FOAM_TILE);
    
    
    let detail_uv = wp_naval_ocean_foam_foam_layout(xz, wind + wp_naval_ocean_foam_DETAIL_TURN, stretch, wp_naval_ocean_foam_FOAM_TILE / wp_naval_ocean_foam_DETAIL_SCALE);
    let fray = (wp_sample_bias(map, map_sampler, detail_uv, -1.0).r - 0.5) * wp_naval_ocean_foam_DETAIL_GAIN * (1.0 - wp_naval_ocean_foam_foam_blur(detail_uv));
    var lace = wp_sample_bias(map, map_sampler, uv, -1.0);
    lace.r = clamp(lace.r + fray, 0.0, 1.0);
    return wp_naval_ocean_foam_FoamPatterns(
        lace,
        wp_naval_ocean_foam_foam_blur(uv),
        clamp(wp_sample_bias(map, map_sampler, streak_uv, -1.0).r + fray, 0.0, 1.0),
        wp_naval_ocean_foam_foam_blur(streak_uv),
        lerp(near_bands.b, streak_mean, coarse_blur),
        lerp((near_bands.g + far_bands.g) * 0.5, 0.5, coarse_blur),
        near_bands,
        coarse_blur,
        wp_sample_bias(map, map_sampler, churn_uv, -1.0).a,
    );
}
