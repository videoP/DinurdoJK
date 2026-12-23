

float3 crest_transmission(float3 view, float3 sun, float3 radiance, float3 tint, float crest) {
    let flat_view = normalize(float3(view.x, 0.0, view.z) + float3(1e-6, 0.0, 0.0));
    let flat_sun = normalize(float3(sun.x, 0.0, sun.z) + float3(1e-6, 0.0, 0.0));
    let against = max(dot(-flat_view, flat_sun), 0.0);
    return tint * radiance * (pow(against, 4.0) * crest * 0.04);
}
