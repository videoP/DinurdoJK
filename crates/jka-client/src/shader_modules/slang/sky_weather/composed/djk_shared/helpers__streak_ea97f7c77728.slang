
float4 streak(RainVertex djk_in) {
    let offset = abs(djk_in.across);
    let profile = 1.0 - ramp(djk_in.half_width - MARGIN, djk_in.half_width + MARGIN, offset);
    let ends = ramp(-djk_in.half_width, djk_in.half_width * 0.5, djk_in.along) * (1.0 - ramp(djk_in.pixels - djk_in.half_width * 0.5, djk_in.pixels + djk_in.half_width, djk_in.along));
    let edge_light = min(offset / max(djk_in.half_width, 0.5), 1.0);
    let radiance = lerp(djk_in.core, djk_in.rim, edge_light * edge_light) + djk_in.glint;
    let alpha = djk_in.alpha * profile * ends;
    return float4(radiance * alpha, alpha);
}
