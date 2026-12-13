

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


float4 companion_sample_roughness(float2 uv) {
if ((PBR_COMPANION_SAMPLER)) { return textureSample(roughness_texture, pbr_sampler, uv); }
    return textureSample(roughness_texture, base_sampler, uv);
}


float4 companion_sample_metallic(float2 uv) {
if ((PBR_COMPANION_SAMPLER)) { return textureSample(metallic_texture, pbr_sampler, uv); }
    return textureSample(metallic_texture, base_sampler, uv);
}


float4 companion_sample_specular(float2 uv) {
if ((PBR_COMPANION_SAMPLER)) { return textureSample(specular_texture, pbr_sampler, uv); }
    return textureSample(specular_texture, base_sampler, uv);
}
