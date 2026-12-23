

float3 clustered_dynamic_light_pbr(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
if ((!(ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u)) {
        return float3(0.0);
    }
    if (baked_local_receiver(input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !dynamic_light_debug_enabled()) {
        return float3(0.0);
    }
    let cluster = cluster_for_fragment(input);
    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    let n = surface.n;
    let v = surface.v;
    var illumination = float3(0.0);
    for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        if (local_light_already_baked(light,input)) { continue; }
        if ((!direct_light_source_enabled(light))) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if ((distance_to_light >= radius || distance_to_light <= 0.0001)) {
            continue;
        }
        if ((quad_light(light))) {
            
            
            let form_factor = quad_light_form_factor(light, input.world_position, n);
            if ((form_factor > 0.0)) {
                illumination += albedo * light.color_intensity.rgb
                    * quad_light_radiance(light, distance_to_light) * form_factor
                    * local_light_shadow_rgb(light, input.world_position, n);
            }
            continue;
        }
        let l = delta / distance_to_light;
        let h = normalize(v + l);
        let ndotl = max(dot(n, l), 0.0);
        let emission_visibility = emitter_visibility(light, l);
        if ((emission_visibility <= 0.0)) {
            continue;
        }
        if ((ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5)) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if ((!q3map_fast_contribution_visible(light_scalar))) {
                continue;
            }
            let shadow_visibility = local_light_shadow_rgb(light, input.world_position, n);
            
            
            let radiance = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            illumination += albedo * radiance;
            continue;
        }
        if ((ndotl <= 0.0)) {
            continue;
        }
        let shadow_visibility = local_light_shadow_rgb(light, input.world_position, n);
        let attenuation = local_light_attenuation(light, distance_to_light);
        let radiance = light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emission_visibility
            * shadow_visibility
            * local_light_surface_scale(light);
        illumination += evaluate_clustered_pbr_value(surface, h, l, albedo,
            radiance, ndotl, local_light_already_baked(light,input));
    }
    return illumination;
}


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
