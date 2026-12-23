// WP04 translated source fragment: crates/blue-water-gpu/src/underwater_optics.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




float3 jka_underwater_spectral_transmission(float path, float range) {
    let ratios = float3(38.0 / 7.5, 38.0 / 22.0, 1.0);
    return exp2(-4.321928 * ratios * max(path, 0.0) / max(range, 0.001));
}

float3 jka_underwater_spectral_medium(float3 scene, float3 tint, float path, float visibility, float eye_depth, float darkening) {
    let transmission = jka_underwater_spectral_transmission(path, visibility);
    let downwelling = jka_underwater_spectral_transmission(eye_depth, darkening);
    return scene * transmission + tint * downwelling * (1.0 - transmission);
}


