// WP04 translated source fragment: crates/jka-client-core/src/shader_modules/materials/pbr_surface.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct PbrSettings {
    uint4 values;
    float4 deluxe;
};



float3x3 geometric_frame(VertexOut wp_input) {
    let geometric = normalize(wp_input.world_normal);
    var helper = float3(0.0, 0.0, 1.0);
    if (abs(geometric.z) > 0.9) {
        helper = float3(0.0, 1.0, 0.0);
    }
    let tangent = normalize(cross(helper, geometric));
    let bitangent = normalize(cross(geometric, tangent));
    return float3x3(tangent, bitangent, geometric);
}

float3x3 cotangent_frame(VertexOut wp_input) {
    let geometric = normalize(wp_input.world_normal);
    let dp1 = ddx(wp_input.world_position);
    let dp2 = ddy(wp_input.world_position);
    let duv1 = ddx(wp_input.uv);
    let duv2 = ddy(wp_input.uv);
    let determinant = duv1.x * duv2.y - duv1.y * duv2.x;
    if (abs(determinant) <= 1e-4 * length(duv1) * length(duv2)) {
        return geometric_frame(wp_input);
    }
    let tangent = normalize((dp1 * duv2.y - dp2 * duv1.y) / determinant);
    let bitangent = normalize((-dp1 * duv2.x + dp2 * duv1.x) / determinant);
    return float3x3(tangent, bitangent, geometric);
}

float4 companion_sample_height(float2 uv, float2 uv_dx, float2 uv_dy) {
    if (PBR_COMPANION_SAMPLER) {
        if (POM_MIP_AWARE) {
            return wp_sample_grad(height_texture, pbr_sampler, uv, uv_dx, uv_dy);
        }
        return wp_sample_level(height_texture, pbr_sampler, uv, 0.0);
    }
    if (POM_MIP_AWARE) {
        return wp_sample_grad(height_texture, base_sampler, uv, uv_dx, uv_dy);
    }
    return wp_sample_level(height_texture, base_sampler, uv, 0.0);
}

float4 companion_sample_normal(float2 uv) {
    if (PBR_COMPANION_SAMPLER) {
        return wp_sample(normal_texture, pbr_sampler, uv);
    }
    return wp_sample(normal_texture, base_sampler, uv);
}

float2 parallax_uv(VertexOut wp_input, float3x3 shared_frame) {
    if (!ENABLE_POM || (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) == 0u) {
        return wp_input.uv;
    }
    var frame = shared_frame;
    if (!PBR_SHARED_TANGENT_FRAME) {
        frame = cotangent_frame(wp_input);
    }
    let view_world = normalize(camera.camera_pos_time.xyz - wp_input.world_position);
    let view_ts = float3(
        dot(view_world, frame[0]),
        dot(view_world, frame[1]),
        dot(view_world, frame[2])
    );
    if (view_ts.z <= 0.05) {
        return wp_input.uv;
    }

    let renderer_height_scale = max(float(pbr_settings.values.z) * 0.001, 0.001);
    let height_scale = select(material.params.y > 0.0, material.params.y, renderer_height_scale);
    let grazing = 1.0 - clamp(view_ts.z, 0.0, 1.0);
    var layer_count = uint(round(lerp(8.0, 24.0, grazing)));
    let uv_dx = ddx(wp_input.uv);
    let uv_dy = ddy(wp_input.uv);
    if (POM_ADAPTIVE_STEPS) {
        
        
        
        let uv_per_pixel = max(max(length(uv_dx), length(uv_dy)), 1e-6);
        let max_uv_shift = length((view_ts.xy / max(view_ts.z, 0.1)) * height_scale);
        let displacement_pixels = max_uv_shift / uv_per_pixel;
        if (displacement_pixels < 0.35) {
            return wp_input.uv;
        }
        let screen_layers = clamp(ceil(displacement_pixels * 2.0), 4.0, 24.0);
        layer_count = max(4u, min(layer_count, uint(screen_layers)));
    }
    let safe_layer_count = max(layer_count, 1u);
    let layer_depth = 1.0 / float(safe_layer_count);
    let uv_step = (view_ts.xy / max(view_ts.z, 0.1)) * height_scale / float(safe_layer_count);

    var uv = wp_input.uv;
    var previous_uv = uv;
    var current_layer_depth = 0.0;
    let first_height_sample = companion_sample_height(uv, uv_dx, uv_dy);
    var sampled_depth = 1.0 - select((material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u, first_height_sample.a, first_height_sample.r);
    var previous_sampled_depth = sampled_depth;
    var i = 0u;
    while (true) {
        if (i >= layer_count || current_layer_depth >= sampled_depth) {
            break;
        }
        previous_uv = uv;
        previous_sampled_depth = sampled_depth;
        uv -= uv_step;
        current_layer_depth += layer_depth;
        let height_sample = companion_sample_height(uv, uv_dx, uv_dy);
        sampled_depth = 1.0 - select((material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u, height_sample.a, height_sample.r);
        i += 1u;
    }

    
    
    let after = sampled_depth - current_layer_depth;
    let before = previous_sampled_depth - (current_layer_depth - layer_depth);
    let denominator = after - before;
    var weight = 0.5;
    if (abs(denominator) >= 1e-5) {
        weight = clamp(after / denominator, 0.0, 1.0);
    }
    return lerp(uv, previous_uv, weight);
}

float3 cotangent_normal(VertexOut wp_input, float2 uv, float3x3 shared_frame) {
    let geometric = normalize(wp_input.world_normal);
    if (!ENABLE_PBR || (material_flags() & MATERIAL_FLAG_NORMAL_MAP) == 0u) {
        return geometric;
    }
    var map_normal = companion_sample_normal(uv).xyz * 2.0 - float3(1.0);
    // rend2 CalcNormal (lightall.glsl): scale XY, then rebuild Z, so two-
    // channel BC5 normals (rend2 LATC2) decode like uncompressed ones.
    map_normal.x = map_normal.x * material.pbr_params0.x;
    map_normal.y = map_normal.y * material.pbr_params0.y;
    map_normal.z = sqrt(clamp(1.0 - map_normal.x * map_normal.x - map_normal.y * map_normal.y, 0.0, 1.0));
    var frame = shared_frame;
    if (!PBR_SHARED_TANGENT_FRAME) {
        frame = cotangent_frame(wp_input);
    }
    return normalize(frame[0] * map_normal.x + frame[1] * map_normal.y + frame[2] * map_normal.z);
}



float4 companion_sample_roughness(float2 uv) {
    if (PBR_COMPANION_SAMPLER) { return wp_sample(roughness_texture, pbr_sampler, uv); }
    return wp_sample(roughness_texture, base_sampler, uv);
}

float4 companion_sample_metallic(float2 uv) {
    if (PBR_COMPANION_SAMPLER) { return wp_sample(metallic_texture, pbr_sampler, uv); }
    return wp_sample(metallic_texture, base_sampler, uv);
}

float4 companion_sample_specular(float2 uv) {
    if (PBR_COMPANION_SAMPLER) { return wp_sample(specular_texture, pbr_sampler, uv); }
    return wp_sample(specular_texture, base_sampler, uv);
}

struct PbrMaterialSample {
    float roughness;
    float metallic;
    float ao;
    float3 dielectric_f0;
    float specular_scale;
};



struct PbrSurface {
    float3 geometric_n;
    float3 n;
    float3 specular_n;
    float3 v;
    float roughness;
    float metallic;
    float ao;
    float3 f0;
    float3 baked_f0;
};

PbrSurface default_pbr_surface(VertexOut wp_input, float3 albedo, WeatherSurfaceResponse weather) {
    var result: PbrSurface = (PbrSurface)0;
    let geometric = normalize(wp_input.world_normal);
    result.geometric_n = geometric;
    result.n = geometric;
    result.specular_n = weather_reflection_normal(geometric, weather);
    result.v = normalize(camera.camera_pos_time.xyz - wp_input.world_position);
    result.roughness = weather_wet_roughness(0.65, weather);
    result.metallic = 0.0;
    result.ao = 1.0;
    result.f0 = float3(0.04);
    result.baked_f0 = result.f0;
    return result;
}

PbrSurface evaluate_pbr_surface(VertexOut wp_input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame) {
    var result = default_pbr_surface(wp_input, albedo, weather);
    result.n = cotangent_normal(wp_input, uv, shared_frame);
    result.specular_n = weather_reflection_normal(result.n, weather);
    let pbr = sample_pbr_material(uv);
    result.roughness = weather_wet_roughness(pbr.roughness, weather);
    result.metallic = pbr.metallic;
    result.ao = pbr.ao;
    result.f0 = lerp(pbr.dielectric_f0, albedo, pbr.metallic) * pbr.specular_scale;
    result.baked_f0 = result.f0;
    if (pbr_settings.values.w != 0u) {
        result.baked_f0 = lerp(pbr.dielectric_f0, legacy_rgb_encode(albedo), pbr.metallic) * pbr.specular_scale;
    }
    return result;
}

PbrSurface pbr_surface_for_path(VertexOut wp_input, float3 albedo, float2 uv, WeatherSurfaceResponse weather, float3x3 shared_frame, PbrSurface shared_surface) {
    if (PBR_SHARED_MATERIAL_EVAL ||
        (ENABLE_SURFACE_DEFORMATION && ninja_snow_receiver_active(wp_input.shell_kind, material_flags_w(), material_tc_gen(), material_flags()))) {
        return shared_surface;
    }
    return evaluate_pbr_surface(wp_input, albedo, uv, weather, shared_frame);
}



