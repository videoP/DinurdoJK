// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section PbrSettings
struct PbrSettings {
    // x: PBR companions, y: parallax, z: height scale * 1000,
    // w: bit 0 LDR baked BRDF, bit 1 promoted lightmaps retain UNORM intensity.
    values: vec4<u32>,
    // x: directional baked lighting enabled, y: deluxe specular scale,
    // z: detail distance fade enabled, w: detail fade distance in JKA units.
    deluxe: vec4<f32>,
};
// @djk-endsection

// @djk-section geometric_frame
fn geometric_frame(input: VertexOut) -> mat3x3<f32> {
    let geometric = normalize(input.world_normal);
    var helper = vec3<f32>(0.0, 0.0, 1.0);
    if (abs(geometric.z) > 0.9) {
        helper = vec3<f32>(0.0, 1.0, 0.0);
    }
    let tangent = normalize(cross(helper, geometric));
    let bitangent = normalize(cross(geometric, tangent));
    return mat3x3<f32>(tangent, bitangent, geometric);
}

fn cotangent_frame(input: VertexOut) -> mat3x3<f32> {
    let geometric = normalize(input.world_normal);
    let dp1 = dpdx(input.world_position);
    let dp2 = dpdy(input.world_position);
    let duv1 = dpdx(input.uv);
    let duv2 = dpdy(input.uv);
    let determinant = duv1.x * duv2.y - duv1.y * duv2.x;
    // Relative test (sine of the angle between the UV gradients). An absolute
    // threshold trips on close-up texels (tiny per-pixel UV change) and swaps
    // in the arbitrary geometric frame past a fixed view distance.
    if (abs(determinant) <= 1e-4 * length(duv1) * length(duv2)) {
        return geometric_frame(input);
    }
    let tangent = normalize((dp1 * duv2.y - dp2 * duv1.y) / determinant);
    let bitangent = normalize((-dp1 * duv2.x + dp2 * duv1.x) / determinant);
    return mat3x3<f32>(tangent, bitangent, geometric);
}

fn companion_sample_height(uv: vec2<f32>, uv_dx: vec2<f32>, uv_dy: vec2<f32>) -> vec4<f32> {
    if (PBR_COMPANION_SAMPLER) {
        if (POM_MIP_AWARE) {
            return textureSampleGrad(height_texture, pbr_sampler, uv, uv_dx, uv_dy);
        }
        return textureSampleLevel(height_texture, pbr_sampler, uv, 0.0);
    }
    if (POM_MIP_AWARE) {
        return textureSampleGrad(height_texture, base_sampler, uv, uv_dx, uv_dy);
    }
    return textureSampleLevel(height_texture, base_sampler, uv, 0.0);
}

fn companion_sample_normal(uv: vec2<f32>) -> vec4<f32> {
    if (PBR_COMPANION_SAMPLER) {
        return textureSample(normal_texture, pbr_sampler, uv);
    }
    return textureSample(normal_texture, base_sampler, uv);
}

fn parallax_uv(input: VertexOut, shared_frame: mat3x3<f32>) -> vec2<f32> {
    if (!ENABLE_POM || (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) == 0u) {
        return input.uv;
    }
    var frame = shared_frame;
    if (!PBR_SHARED_TANGENT_FRAME) {
        frame = cotangent_frame(input);
    }
    let view_world = normalize(camera.camera_pos_time.xyz - input.world_position);
    let view_ts = vec3<f32>(
        dot(view_world, frame[0]),
        dot(view_world, frame[1]),
        dot(view_world, frame[2])
    );
    if (view_ts.z <= 0.05) {
        return input.uv;
    }

    let renderer_height_scale = max(f32(pbr_settings.values.z) * 0.001, 0.001);
    let height_scale = select(renderer_height_scale, material.params.y, material.params.y > 0.0);
    let grazing = 1.0 - clamp(view_ts.z, 0.0, 1.0);
    var layer_count = u32(round(mix(8.0, 24.0, grazing)));
    let uv_dx = dpdx(input.uv);
    let uv_dy = dpdy(input.uv);
    if (POM_ADAPTIVE_STEPS) {
        // Estimate how much the full parallax ray can move in screen pixels.
        // Sub-pixel displacement is invisible, while larger displacement earns
        // progressively more layers up to the original angle-driven budget.
        let uv_per_pixel = max(max(length(uv_dx), length(uv_dy)), 1e-6);
        let max_uv_shift = length((view_ts.xy / max(view_ts.z, 0.1)) * height_scale);
        let displacement_pixels = max_uv_shift / uv_per_pixel;
        if (displacement_pixels < 0.35) {
            return input.uv;
        }
        let screen_layers = clamp(ceil(displacement_pixels * 2.0), 4.0, 24.0);
        layer_count = max(4u, min(layer_count, u32(screen_layers)));
    }
    let safe_layer_count = max(layer_count, 1u);
    let layer_depth = 1.0 / f32(safe_layer_count);
    let uv_step = (view_ts.xy / max(view_ts.z, 0.1)) * height_scale / f32(safe_layer_count);

    var uv = input.uv;
    var previous_uv = uv;
    var current_layer_depth = 0.0;
    let first_height_sample = companion_sample_height(uv, uv_dx, uv_dy);
    var sampled_depth = 1.0 - select(first_height_sample.r, first_height_sample.a, (material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u);
    var previous_sampled_depth = sampled_depth;
    var i = 0u;
    loop {
        if (i >= layer_count || current_layer_depth >= sampled_depth) {
            break;
        }
        previous_uv = uv;
        previous_sampled_depth = sampled_depth;
        uv -= uv_step;
        current_layer_depth += layer_depth;
        let height_sample = companion_sample_height(uv, uv_dx, uv_dy);
        sampled_depth = 1.0 - select(height_sample.r, height_sample.a, (material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u);
        i += 1u;
    }

    // Linear refinement between the last two layer intersections removes most
    // of the visible stepping without a second expensive search loop.
    let after = sampled_depth - current_layer_depth;
    let before = previous_sampled_depth - (current_layer_depth - layer_depth);
    let denominator = after - before;
    var weight = 0.5;
    if (abs(denominator) >= 1e-5) {
        weight = clamp(after / denominator, 0.0, 1.0);
    }
    return mix(uv, previous_uv, weight);
}

fn cotangent_normal(input: VertexOut, uv: vec2<f32>, shared_frame: mat3x3<f32>) -> vec3<f32> {
    let geometric = normalize(input.world_normal);
    if (!ENABLE_PBR || (material_flags() & MATERIAL_FLAG_NORMAL_MAP) == 0u) {
        return geometric;
    }
    var map_normal = companion_sample_normal(uv).xyz * 2.0 - vec3<f32>(1.0);
    // rend2 CalcNormal (lightall.glsl): scale XY, then rebuild Z, so two-
    // channel BC5 normals (rend2 LATC2) decode like uncompressed ones.
    map_normal.x = map_normal.x * material.pbr_params0.x;
    map_normal.y = map_normal.y * material.pbr_params0.y;
    map_normal.z = sqrt(clamp(1.0 - map_normal.x * map_normal.x - map_normal.y * map_normal.y, 0.0, 1.0));
    var frame = shared_frame;
    if (!PBR_SHARED_TANGENT_FRAME) {
        frame = cotangent_frame(input);
    }
    return normalize(frame[0] * map_normal.x + frame[1] * map_normal.y + frame[2] * map_normal.z);
}
// @djk-endsection

// @djk-section material_map_debug
override MATERIAL_MAP_DEBUG: u32 = 1u;

@fragment fn fs_material_map_debug(input: VertexOut) -> @location(0) vec4<f32> {
    let flags = material_flags();
    let map_flag = select(MATERIAL_FLAG_NORMAL_MAP, MATERIAL_FLAG_HEIGHT_MAP, MATERIAL_MAP_DEBUG == 2u);
    let has_map = (flags & map_flag) != 0u;
    // The opaque stage establishes coverage. Ignore decorative blended
    // stages, but let a diffuse filter stage replace a preceding lightmap.
    if ((flags & MATERIAL_FLAG_OPAQUE_STAGE) == 0u
        && !has_map && (material_flags_w() & MATERIAL_FLAG_REVERSE_LIGHTMAP_DIFFUSE) == 0u) {
        discard;
    }
    if (ENABLE_ALPHA_TEST && material.params.x != 0.0) {
        let texture_alpha = textureSample(base_texture, base_sampler, input.uv).a;
        var stage_alpha = material.color.a;
        if ((flags & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
            stage_alpha *= input.color.a;
        } else if ((flags & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
            stage_alpha *= 1.0 - input.color.a;
        }
        let alpha = texture_alpha * apply_wave_gens(vec4<f32>(1.0, 1.0, 1.0, stage_alpha)).a;
        let mask_alpha = select(alpha, texture_alpha * material.color.a, (flags & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
        if (material_alpha_rejects(mask_alpha)) {
            discard;
        }
    }

    // Use pre-parallax UVs to show the height pattern without its own UV shift.
    var rgb = vec3<f32>(1.0, 0.0, 1.0);
    if (has_map) {
        if (MATERIAL_MAP_DEBUG == 2u) {
            let height = companion_sample_height(input.uv, dpdx(input.uv), dpdy(input.uv));
            rgb = vec3<f32>(select(height.r, height.a, (flags & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u));
        } else {
            rgb = companion_sample_normal(input.uv).rgb;
        }
    }
    if (!LEGACY_WORLD_ENCODED_BLEND) {
        rgb = legacy_rgb_decode(rgb);
    }
    return vec4<f32>(rgb, 1.0);
}

@fragment fn fs_material_map_skip() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
// @djk-endsection

// @djk-section companion_sample_roughness
fn companion_sample_roughness(uv: vec2<f32>) -> vec4<f32> {
    if (PBR_COMPANION_SAMPLER) { return textureSample(roughness_texture, pbr_sampler, uv); }
    return textureSample(roughness_texture, base_sampler, uv);
}

fn companion_sample_metallic(uv: vec2<f32>) -> vec4<f32> {
    if (PBR_COMPANION_SAMPLER) { return textureSample(metallic_texture, pbr_sampler, uv); }
    return textureSample(metallic_texture, base_sampler, uv);
}

fn companion_sample_specular(uv: vec2<f32>) -> vec4<f32> {
    if (PBR_COMPANION_SAMPLER) { return textureSample(specular_texture, pbr_sampler, uv); }
    return textureSample(specular_texture, base_sampler, uv);
}

struct PbrMaterialSample {
    roughness: f32,
    metallic: f32,
    ao: f32,
    dielectric_f0: vec3<f32>,
    specular_scale: f32,
};
// @djk-endsection

// @djk-section PbrSurface
struct PbrSurface {
    geometric_n: vec3<f32>,
    n: vec3<f32>,
    specular_n: vec3<f32>,
    v: vec3<f32>,
    roughness: f32,
    metallic: f32,
    ao: f32,
    f0: vec3<f32>,
    baked_f0: vec3<f32>,
};

fn default_pbr_surface(input: VertexOut, albedo: vec3<f32>, weather: WeatherSurfaceResponse) -> PbrSurface {
    var result: PbrSurface;
    let geometric = normalize(input.world_normal);
    result.geometric_n = geometric;
    result.n = geometric;
    result.specular_n = weather_reflection_normal(geometric, weather);
    result.v = normalize(camera.camera_pos_time.xyz - input.world_position);
    result.roughness = weather_wet_roughness(0.65, weather);
    result.metallic = 0.0;
    result.ao = 1.0;
    result.f0 = vec3<f32>(0.04);
    result.baked_f0 = result.f0;
    return result;
}

fn evaluate_pbr_surface(
    input: VertexOut,
    albedo: vec3<f32>,
    uv: vec2<f32>,
    weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>,
) -> PbrSurface {
    var result = default_pbr_surface(input, albedo, weather);
    result.n = cotangent_normal(input, uv, shared_frame);
    result.specular_n = weather_reflection_normal(result.n, weather);
    let pbr = sample_pbr_material(uv);
    result.roughness = weather_wet_roughness(pbr.roughness, weather);
    result.metallic = pbr.metallic;
    result.ao = pbr.ao;
    result.f0 = mix(pbr.dielectric_f0, albedo, pbr.metallic) * pbr.specular_scale;
    result.baked_f0 = result.f0;
    if (pbr_settings.values.w != 0u) {
        result.baked_f0 = mix(pbr.dielectric_f0, legacy_rgb_encode(albedo), pbr.metallic) * pbr.specular_scale;
    }
    return result;
}

fn pbr_surface_for_path(
    input: VertexOut,
    albedo: vec3<f32>,
    uv: vec2<f32>,
    weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>,
    shared_surface: PbrSurface,
) -> PbrSurface {
    if (PBR_SHARED_MATERIAL_EVAL ||
        (ENABLE_SURFACE_DEFORMATION && ninja_snow_receiver_active(input.shell_kind, material_flags_w(), material_tc_gen(), material_flags()))) {
        return shared_surface;
    }
    return evaluate_pbr_surface(input, albedo, uv, weather, shared_frame);
}
// @djk-endsection
