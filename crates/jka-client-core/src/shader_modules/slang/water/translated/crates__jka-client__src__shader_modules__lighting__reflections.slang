// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/lighting/reflections.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct PlanarReflectionSettings {
    float4 planes[4];
    float4 viewport;
    float4 debug;
};



float3 reflection_probe_specular(VertexOut wp_input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface, float3 lighting) {
    if (!ENABLE_PBR || (lighting_settings.feature_flags.w & 256u) == 0u || (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) == 0u) {
        return float3(0.0);
    }
    let surface = pbr_surface_for_path(wp_input, albedo, uv, weather, shared_frame, shared_surface);
    
    
    let offset = (wp_input.world_position - material.reflection_probe.xyz) / max(material.reflection_probe.w, 1.0);
    let reflection = reflect(-surface.v, surface.specular_n) + offset;
    let jka_reflection = float3(reflection.x, -reflection.z, reflection.y);
    let lod = surface.roughness * float(min(max(wp_levels(reflection_probe_texture), 1u) - 1u, 6u));
    let environment = wp_sample_level(reflection_probe_texture, reflection_probe_sampler, jka_reflection, lod);
    let light_luma = dot(lighting, float3(0.2126, 0.7152, 0.0722));
    let light_scale = clamp(light_luma / max(environment.a, 0.0001), 0.0, 1.0);
    let nv = clamp(abs(dot(surface.specular_n, surface.v)) + 1e-5, 0.0, 1.0);
    let dfg = wp_sample_level(environment_brdf, reflection_probe_sampler, vec2(surface.roughness, nv), 0.0).rg;
    return environment.rgb * light_scale * (surface.f0 * surface.ao * dfg.x + float3(dfg.y));
}



bool material_matches_planar_plane(float4 selected_plane) {
    let material_len2 = dot(material.planar_plane.xyz, material.planar_plane.xyz);
    if (material_len2 <= 0.5) {
        return false;
    }
    let material_n = normalize(material.planar_plane.xyz);
    let selected_n = normalize(selected_plane.xyz);
    let alignment = dot(material_n, selected_n);
    let plane_delta = select(alignment >= 0.0, abs(material.planar_plane.w - selected_plane.w), abs(material.planar_plane.w + selected_plane.w));
    return abs(alignment) > 0.999 && plane_delta < 2.0;
}



int planar_slot_for_surface(VertexOut wp_input, bool promoted_environment) {
    if (!ENABLE_PLANAR_REFLECTIONS || planar_reflection.viewport.z <= 0.5) {
        return -1;
    }
    let active_count = min(uint(planar_reflection.viewport.z + 0.5), 4u);
    for (var slot = 0u; slot < 4u; slot = slot + 1u) {
        if (slot >= active_count) {
            break;
        }
        let selected_plane = planar_reflection.planes[slot];
        let selected_n_len2 = dot(selected_plane.xyz, selected_plane.xyz);
        if (selected_n_len2 <= 0.5) {
            continue;
        }
        if (promoted_environment) {
            
            
            
            let selected_n = normalize(selected_plane.xyz);
            let distance_to_plane = abs(dot(selected_n, wp_input.world_position) + selected_plane.w);
            if (distance_to_plane < 0.5) {
                return int(slot);
            }
        } else if (material_matches_planar_plane(selected_plane)) {
            return int(slot);
        }
    }
    return -1;
}

float4 load_planar_texel(int2 pixel, int2 maximum, int slot) {
    return wp_load(planar_reflection_texture, clamp(pixel, int2(0), maximum), slot, 0);
}

float4 sample_planar_reflection(float2 fragment_position, int slot, bool soften_environment) {
    let dimensions_u = wp_dims(planar_reflection_texture);
    let dimensions = float2(float(dimensions_u.x), float(dimensions_u.y));
    let main_viewport = max(planar_reflection.viewport.xy, float2(1.0));
    let pixel = int2(floor(fragment_position * dimensions / main_viewport));
    let maximum = int2(
        max(int(dimensions_u.x) - 1, 0),
        max(int(dimensions_u.y) - 1, 0)
    );
    let center = load_planar_texel(pixel, maximum, slot);
    if (!soften_environment) {
        return center;
    }

    
    
    
    
    
    
    let uv = clamp(
        fragment_position / main_viewport,
        float2(0.0),
        float2(1.0)
    );
    let texel = 1.0 / max(dimensions, float2(1.0));
    let radius = texel * 3.0;
    let softened =
        wp_sample_level(planar_reflection_texture, planar_reflection_sampler, uv, slot, 0.0) * 0.36
        + wp_sample_level(planar_reflection_texture, planar_reflection_sampler, uv + float2(radius.x, 0.0), slot, 0.0) * 0.16
        + wp_sample_level(planar_reflection_texture, planar_reflection_sampler, uv - float2(radius.x, 0.0), slot, 0.0) * 0.16
        + wp_sample_level(planar_reflection_texture, planar_reflection_sampler, uv + float2(0.0, radius.y), slot, 0.0) * 0.16
        + wp_sample_level(planar_reflection_texture, planar_reflection_sampler, uv - float2(0.0, radius.y), slot, 0.0) * 0.16;
    return float4(softened.rgb * 0.90, softened.a);
}



