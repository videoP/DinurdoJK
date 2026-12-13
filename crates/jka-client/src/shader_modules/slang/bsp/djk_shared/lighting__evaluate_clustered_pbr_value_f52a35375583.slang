




float3 evaluate_clustered_pbr_value(PbrSurface surface, float3 h, float3 l, float3 albedo, float3 radiance, float ndotl, bool already_baked) {
let specular_n = surface.specular_n;
    let v = surface.v;
    let ndf = distribution_ggx(specular_n, h, surface.roughness);
    let g = geometry_smith(specular_n, v, l, surface.roughness);
    let f = fresnel_schlick(max(dot(h, v), 0.0), surface.f0);
    let spec_ndotl = max(dot(specular_n, l), 0.0);
    let denominator = max(4.0 * max(dot(specular_n, v), 0.0) * max(spec_ndotl, 1e-4), 1e-4);
    let specular = (ndf * g / denominator) * f;
    let kd = (float3(1.0) - f) * (1.0 - surface.metallic);
    let diffuse = kd * albedo / 3.14159265359;
    return djk_select(diffuse * radiance * ndotl,float3(0.0),already_baked) + specular * radiance * spec_ndotl;
}
