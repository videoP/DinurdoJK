// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/lighting/brdf.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




float distribution_ggx(float3 n, float3 h, float roughness) {
    let a = roughness * roughness;
    let a2 = a * a;
    let ndoth = max(dot(n, h), 0.0);
    let ndoth2 = ndoth * ndoth;
    let denominator = ndoth2 * (a2 - 1.0) + 1.0;
    return a2 / max(3.14159265359 * denominator * denominator, 1e-5);
}

float geometry_schlick_ggx(float ndotv, float roughness) {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return ndotv / max(ndotv * (1.0 - k) + k, 1e-5);
}

float geometry_smith(float3 n, float3 v, float3 l, float roughness) {
    return geometry_schlick_ggx(max(dot(n, v), 0.0), roughness)
        * geometry_schlick_ggx(max(dot(n, l), 0.0), roughness);
}

float3 fresnel_schlick(float cos_theta, float3 f0) {
    
    
    let x = clamp(1.0 - cos_theta, 0.0, 1.0);
    let x2 = x * x;
    return f0 + (float3(1.0) - f0) * (x2 * x2 * x);
}




float smith_ggx_visibility(float ndotv, float ndotl, float roughness) {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return 0.25 / ((ndotv * (1.0 - k) + k) * (ndotl * (1.0 - k) + k));
}



