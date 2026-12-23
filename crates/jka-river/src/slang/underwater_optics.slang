// Shared JKA spectral underwater optics for Blue Water lake and native river.
// Matches the legacy Hybrid ratios (38 / 7.5, 38 / 22, 1) and the five-percent
// Beer-Lambert normalization. Callers supply their own physical path length,
// submerged test, waterline treatment, and world-unit conversion.

float3 jka_underwater_spectral_transmission(float path, float range) {
    let ratios = float3(38.0 / 7.5, 38.0 / 22.0, 1.0);
    return exp2(-4.321928 * ratios * max(path, 0.0) / max(range, 0.001));
}

float3 jka_underwater_spectral_medium(float3 scene, float3 tint, float path, float visibility, float eye_depth, float darkening) {
    let transmission = jka_underwater_spectral_transmission(path, visibility);
    let downwelling = jka_underwater_spectral_transmission(eye_depth, darkening);
    return scene * transmission + tint * downwelling * (1.0 - transmission);
}
