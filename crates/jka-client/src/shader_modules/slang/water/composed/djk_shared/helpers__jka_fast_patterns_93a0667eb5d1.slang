
wp_naval_ocean_foam_FoamPatterns jka_fast_patterns(float2 xz, float stretch, float3 sun) {
    if (jka_hybrid.breaker.z > 0.5) {
        return wp_naval_ocean_foam_foam_patterns(foam_map, foam_sampler, surface.foam.z, xz, wp_naval_ocean_waves_waves.sea.z, stretch, sun);
    }
    let heading = float2(cos(wp_naval_ocean_waves_waves.sea.z), sin(wp_naval_ocean_waves_waves.sea.z));
    let uv = float2(dot(xz, heading) / stretch, dot(xz, float2(-heading.y, heading.x))) / 40.0;
    let pattern = wp_sample(foam_map, foam_sampler, uv);
    let blur = smoothstep(0.5, 3.0, max(length(ddx(uv)), length(ddy(uv))) * 512.0);
    return wp_naval_ocean_foam_FoamPatterns(pattern, blur, pattern.r, blur, pattern.b, pattern.g, pattern, blur, pattern.a);
}
