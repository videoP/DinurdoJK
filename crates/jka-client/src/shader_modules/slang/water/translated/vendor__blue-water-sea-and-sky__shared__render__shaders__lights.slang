// WP04 translated source fragment: vendor/blue-water-sea-and-sky/shared/render/shaders/lights.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


struct PointLight {
    float4 position;
    float4 color;
    float4 cone;
};struct PointLights {
    uint4 count;
    PointLight lights[8];
};struct SceneFog {
    float4 color;
    float4 params;
};struct LightSample {
    float3 direction;
    float3 radiance;
};float distance_attenuation(float distance, float cutoff, float decay) {
    let falloff = 1.0 / max(pow(distance, decay), 0.01);
    if (cutoff > 0.0) {
        let ratio = distance / cutoff;
        let window = clamp(1.0 - ratio * ratio * ratio * ratio, 0.0, 1.0);
        return falloff * window * window;
    }
    return falloff;
}


LightSample point_light_at(PointLight light, float3 world) {
    let to_light = light.position.xyz - world;
    let distance = length(to_light);
    var wp_out: LightSample = (LightSample)0;
    wp_out.direction = to_light / max(distance, 1e-4);
    wp_out.radiance = light.color.rgb * distance_attenuation(distance, light.position.w, light.color.w);
    if (dot(light.cone.xyz, light.cone.xyz) > 0.5) {
        let inner = lerp(light.cone.w, 1.0, 0.15);
        wp_out.radiance *= smoothstep(light.cone.w, inner, dot(light.cone.xyz, -wp_out.direction));
    }
    return wp_out;
}


uint point_light_count(PointLights lights) {
    return min(lights.count.x, 8u);
}


