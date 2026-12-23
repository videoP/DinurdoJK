
float3 star_of(float4 texel, float2 local, float2 uv, float3 direction, float pixel) {
    let n = STAR_CELLS;
    let limit = sky.star_limit;
    if (texel.z >= limit + 0.5) {
        return float3(0.0);
    }
    let d = (local - texel.xy) * (2.0 / n) / float2(star_warp_slope(uv.x), star_warp_slope(uv.y));
    let u2 = uv.x * uv.x;
    let v2 = uv.y * uv.y;
    let c = u2 + v2 + 1.0;
    let angle2 = ((v2 + 1.0) * d.x * d.x + (u2 + 1.0) * d.y * d.y - uv.x * uv.y * d.x * d.y * 2.0) / (c * c);
    if (angle2 >= STAR_MARGIN * STAR_MARGIN) {
        return float3(0.0);
    }
    let flux = exp2(texel.z * -STAR_FLUX_EXPONENT) * STAR_PEAK * smoothstep(limit + 0.5, limit - 0.5, texel.z);
    let spread = pixel * SPREAD_PX * max(1.0, (1.5 - texel.z) * BRIGHT_SPREAD + 1.0);
    let fall = angle2 / (STAR_MARGIN * STAR_MARGIN);
    let image = exp(angle2 / (spread * spread * -2.0)) * (1.0 - fall * fall);
    let air = 1.0 - smoothstep(0.0, 0.5, direction.y);

    let hue = texel.w - select(texel.w >= STAR_MORE_FROM, STAR_MORE, 0.0);
    let seed = frac(texel.z * float2(71.37, 23.91) + float2(0.37, 0.11));
    let flicker = sin(sky.time * ((seed.x * 2.3 + 1.9) * (2.0 * naval_sky_common_PI)) + seed.y * 40.0) * 0.6
        + sin(sky.time * ((seed.y * 2.9 + 3.1) * (2.0 * naval_sky_common_PI)) + seed.x * 57.0) * 0.4;
    let twinkle = max(flicker * lerp(TWINKLE_ZENITH, TWINKLE_HORIZON, air * air) + 1.0, 0.15);
    let ramp_u = (hue - COLOR_INDEX_LOW) / (COLOR_INDEX_HIGH - COLOR_INDEX_LOW);
    let tint = star_ramp.SampleLevel(linear_clamp, float2(ramp_u, 0.5), 0.0).rgb;
    let color = lerp(tint, float3(1.0), smoothstep(COLOR_FADE.x, COLOR_FADE.y, texel.z) * 0.6);
    return color * flux * image * twinkle;
}
