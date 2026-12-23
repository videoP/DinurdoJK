// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/lighting/light_interface.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct PointLight {
    float4 position_radius;
    float4 color_intensity;
    float4 emitter;
    float4 shape;
    float4 shadow;
};



struct ClusterRecord {
    uint count;
    uint indices[64];
};



float emitter_visibility(PointLight light, float3 direction_to_light) {
    
    
    if (light.shadow.w >= 0.5 && light.emitter.w > 2.5) {
        let cone_cos = dot(normalize(light.emitter.xyz), -direction_to_light);
        let inner = clamp(light.shape.x, -1.0, 1.0);
        let outer = clamp(light.shape.y, -1.0, inner);
        if (inner - outer <= 1.0e-5) {
            return select(cone_cos >= inner, 1.0, 0.0);
        }
        return smoothstep(outer, inner, cone_cos);
    }
    if (light.emitter.w < 0.5) {
        return 1.0;
    }
    let facing = dot(normalize(light.emitter.xyz), -direction_to_light);
    if (light.emitter.w > 1.5) {
        return abs(facing);
    }
    return max(facing, 0.0);
}



