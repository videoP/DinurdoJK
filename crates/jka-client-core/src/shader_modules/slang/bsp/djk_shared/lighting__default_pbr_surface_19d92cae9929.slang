

PbrSurface default_pbr_surface(VertexOut input, float3 albedo, WeatherSurfaceResponse weather) {
PbrSurface result = (PbrSurface)0;
    let geometric = normalize(input.world_normal);
    result.geometric_n = geometric;
    result.n = geometric;
    result.specular_n = weather_reflection_normal(geometric, weather);
    result.v = normalize(camera.camera_pos_time.xyz - input.world_position);
    result.roughness = weather_wet_roughness(0.65, weather);
    result.metallic = 0.0;
    result.ao = 1.0;
    result.f0 = float3(0.04);
    result.baked_f0 = result.f0;
    return result;
}


PbrSurface evaluate_pbr_surface(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame) {
var result = default_pbr_surface(input, albedo, weather);
    result.n = cotangent_normal(input, uv, shared_frame);
    result.specular_n = weather_reflection_normal(result.n, weather);
    let pbr = sample_pbr_material(uv);
    result.roughness = weather_wet_roughness(pbr.roughness, weather);
    result.metallic = pbr.metallic;
    result.ao = pbr.ao;
    result.f0 = lerp(pbr.dielectric_f0, albedo, pbr.metallic) * pbr.specular_scale;
    result.baked_f0 = result.f0;
    if ((pbr_settings.values.w != 0u)) {
        result.baked_f0 = lerp(pbr.dielectric_f0, legacy_rgb_encode(albedo), pbr.metallic) * pbr.specular_scale;
    }
    return result;
}


PbrSurface pbr_surface_for_path(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
if ((PBR_SHARED_MATERIAL_EVAL ||
        (ENABLE_SURFACE_DEFORMATION && ninja_snow_receiver_active(input.shell_kind, material_flags_w(), material_tc_gen(), material_flags())))) {
        return shared_surface;
    }
    return evaluate_pbr_surface(input, albedo, uv, weather, shared_frame);
}


float3 reflection_probe_specular(VertexOut input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface, float3 lighting) {
if ((!ENABLE_PBR || (lighting_settings.feature_flags.w & 256u) == 0u || (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) == 0u)) {
        return float3(0.0);
    }
    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    
    
    let offset = (input.world_position - material.reflection_probe.xyz) / max(material.reflection_probe.w, 1.0);
    let reflection = reflect(-surface.v, surface.specular_n) + offset;
    let jka_reflection = float3(reflection.x, -reflection.z, reflection.y);
    let lod = surface.roughness * float(min(max(textureNumLevels(reflection_probe_texture), 1u) - 1u, 6u));
    let environment = textureSampleLevel(reflection_probe_texture, reflection_probe_sampler, jka_reflection, lod);
    let light_luma = dot(lighting, float3(0.2126, 0.7152, 0.0722));
    let light_scale = clamp(light_luma / max(environment.a, 0.0001), 0.0, 1.0);
    let nv = clamp(abs(dot(surface.specular_n, surface.v)) + 1e-5, 0.0, 1.0);
    let dfg = textureSampleLevel(environment_brdf, reflection_probe_sampler, float2(surface.roughness, nv), 0.0).rg;
    return environment.rgb * light_scale * (surface.f0 * surface.ao * dfg.x + float3(dfg.y));
}


float3 rend2_baked_color(float3 albedo, float3 illumination, float3 diffuse_factor, float3 specular, bool legacy) {
if ((legacy)) {
        return legacy_rgb_decode(legacy_rgb_encode(albedo) * legacy_rgb_encode(illumination) * diffuse_factor + specular);
    }
    return albedo * illumination * diffuse_factor + specular;
}


float3 rend2_baked_light_factors(float geometric_ndotl, float mapped_ndotl) {
let direct_scale = 1.0 / max(geometric_ndotl, 0.25);
    let ambient_share = max(1.0 - geometric_ndotl * direct_scale, 0.0);
    return float3(direct_scale, ambient_share, mapped_ndotl * direct_scale + ambient_share);
}


float rend2_baked_specular_lobe(float roughness, float nh, float nv, float nl) {
let a2 = roughness * roughness;
    let d = (nh * a2 - nh) * nh + 1.0;
    let visibility = 0.5 / max(
        nl * (nv * (1.0 - roughness) + roughness)
        + nv * (nl * (1.0 - roughness) + roughness), 1e-6);
    return a2 * visibility * nl / max(d * d, 1e-8);
}


StaticPbrLighting static_baked_pbr(VertexOut input, float3 albedo, float2 uv, float3 lightmap_color, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
StaticPbrLighting result = (StaticPbrLighting)0;
    result.diffuse_factor = float3(1.0);
    result.specular = float3(0.0);
    result.ibl_radiance = lightmap_color;
    if ((!ENABLE_PBR || !ENABLE_DELUXE)) {
        return result;
    }

    
    
    let geometric_n = normalize(input.world_normal);
    var l = geometric_n;
    let deluxe_sample = textureSample(deluxemap_texture, lightmap_sampler, input.lightmap_uv);
    let jka_direction = deluxe_sample.rgb * 2.0 - float3(1.0);
    let renderer_direction = float3(jka_direction.x, jka_direction.z, -jka_direction.y);
    let compiled_deluxe = pbr_settings.deluxe.x > 0.5 && deluxe_sample.a > 0.5 && dot(renderer_direction, renderer_direction) >= 1e-5;
    if ((compiled_deluxe)) {
        l = normalize(renderer_direction);
    } else if ((static_lightgrid.origin_enabled.w > 0.5)) {
        if ((PBR_VERTEX_LIGHTGRID)) {
            
            
            let interpolated_direction = input.pbr_lightgrid_direction.rgb;
            if ((input.pbr_lightgrid_direction.a > 0.0
                && dot(interpolated_direction, interpolated_direction) > 1e-5)) {
                l = normalize(interpolated_direction);
            }
        } else {
            
            let jka_position = float3(input.world_position.x, -input.world_position.z, input.world_position.y);
            let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
                static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
            let encoded_direction = textureSample(static_lightgrid_direction, static_lightgrid_sampler, uvw);
            if ((encoded_direction.a > 0.0)) {
                l = pbr_lightgrid_direction(encoded_direction.rgb, geometric_n);
            }
        }
    }

    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    return evaluate_baked_pbr_value(result, surface, l, lightmap_color,
        clamp(pbr_settings.deluxe.y, 0.0, 1.0), ENABLE_DELUXE_SPECULAR,
        pbr_settings.values.w != 0u);
}


#include "bsp_micro_shadow.slang"

StaticPbrLighting evaluate_baked_pbr_value(StaticPbrLighting initial, PbrSurface surface, float3 l, float3 lightmap_color, float deluxe_specular_scale, bool enable_specular, bool legacy) {
var result = initial;
    let factors = rend2_baked_light_factors(max(dot(surface.geometric_n, l), 0.0), max(dot(surface.n, l), 0.0));
    // Only the directional part: the ambient share (factors.y) has its own AO.
    let micro = bsp_micro_shadow(surface.ao, surface.n, l);
    let diffuse_light = factors.z - (factors.z - factors.y) * (1.0 - micro);
    result.diffuse_factor = float3(diffuse_light * (1.0 - surface.metallic) * lerp(1.0, surface.ao, factors.y));
    result.ibl_radiance = lightmap_color * (factors.x * 3.14159265359 + factors.y * surface.ao);

    if ((enable_specular && deluxe_specular_scale > 0.0)) {
        let n = surface.specular_n;
        let v = surface.v;
        let ndotl = max(dot(n, l), 0.0);
        let ndotv = abs(dot(n, v)) + 1e-5;
        let half_vector = v + l;
        if ((ndotl > 0.0 && dot(half_vector, half_vector) > 1e-8)) {
            let h = normalize(half_vector);
            let lobe = rend2_baked_specular_lobe(surface.roughness, max(dot(n, h), 0.0), ndotv, ndotl);
            let f = fresnel_schlick(max(dot(h, v), 0.0), djk_select(surface.f0, surface.baked_f0, legacy));
            let radiance = djk_select(lightmap_color, legacy_rgb_encode(lightmap_color), legacy);
            result.specular = f * radiance * factors.x * lobe * deluxe_specular_scale * micro;
        }
    }
    return result;
}
