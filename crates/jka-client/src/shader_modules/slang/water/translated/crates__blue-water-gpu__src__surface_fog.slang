// WP04 translated source fragment: crates/blue-water-gpu/src/surface_fog.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



float3 jka_surface_legacy_fog(float3 color, float3 world) {
    let mode = surface.fog.x;
    if (mode < 0.5) { return color; }
    let delta = world - camera.position;
    let depth = max(surface.fog_color.w, 1e-4);
    var amount = 0.0;
    if (mode < 1.5) {
        let forward = normalize((camera.inverse_view * float4(0.0, 0.0, -1.0, 0.0)).xyz);
        let scaled = max(dot(delta, forward), 0.0) / depth * surface.fog.y;
        amount = 1.0 - exp(-5.5412635 * scaled * scaled);
    } else {
        amount = 1.0 - exp(-length(delta) / depth * surface.fog.y * 0.26);
    }
    return lerp(color, surface.fog_color.rgb, clamp(amount, 0.0, 1.0));
}


