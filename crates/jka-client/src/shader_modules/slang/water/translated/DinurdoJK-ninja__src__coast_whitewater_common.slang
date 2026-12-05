// WP04 translated source fragment: DinurdoJK-ninja/src/coast_whitewater_common.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.








struct NinjaWhitewaterParticle {
    float3 position;
    float age;
    float3 velocity;
    float lifetime;
    float4 color;
    float4 initial_color;
    float2 sprite_size;
    float initial_size;
    uint unique_id;
};float ninja_ww_sphere_mask(float2 uv) {
    let normalized = length(uv - float2(0.5)) / 0.5;
    return saturate((1.0 - normalized) / (1.0 - -3.0));
}








struct NinjaWhitewaterShade {
    float3 emissive;
    float opacity;
};NinjaWhitewaterShade ninja_ww_shade(float4 color, float2 uv, float camera_distance_cm, float3 atmospheric_light, bool front) {
    let near = saturate((camera_distance_cm - 200.0) / 500.0);
    let far = 1.0 - saturate((camera_distance_cm - 3500.0) / 5000.0);
    let opacity = color.a * ninja_ww_sphere_mask(uv) * min(near, far);
    let light = clamp(atmospheric_light, float3(0.0), float3(1.0));
    let lit = select(front, color.rgb, color.rgb * 0.15);
    return NinjaWhitewaterShade(light * lit, opacity);
}


