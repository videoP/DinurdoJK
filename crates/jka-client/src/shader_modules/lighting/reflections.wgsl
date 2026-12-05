// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section PlanarReflectionSettings
struct PlanarReflectionSettings {
    planes: array<vec4<f32>, 4>,
    // xy: main viewport, z: active planar slot count, w: tcGen environment promotion enabled.
    viewport: vec4<f32>,
    // x: 0 normal, 1 candidates, 2 selected plane, 3 texture preview, 4 raw applied sample, 5 binding test.
    debug: vec4<f32>,
};
// @djk-endsection

// @djk-section reflection_probe_specular
fn reflection_probe_specular(
    input: VertexOut, albedo: vec3<f32>, uv: vec2<f32>, weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>, shared_surface: PbrSurface, lighting: vec3<f32>,
) -> vec3<f32> {
    if (!ENABLE_PBR || (lighting_settings.feature_flags.w & 256u) == 0u || (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) == 0u) {
        return vec3<f32>(0.0);
    }
    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    // Rend2 lightall CalcIBLContribution's cheap parallax correction:
    // cubeMapInfo=(probe-camera)/radius, viewDir=camera-fragment.
    let offset = (input.world_position - material.reflection_probe.xyz) / max(material.reflection_probe.w, 1.0);
    let reflection = reflect(-surface.v, surface.specular_n) + offset;
    let jka_reflection = vec3<f32>(reflection.x, -reflection.z, reflection.y);
    let lod = surface.roughness * f32(min(max(textureNumLevels(reflection_probe_texture), 1u) - 1u, 6u));
    let environment = textureSampleLevel(reflection_probe_texture, reflection_probe_sampler, jka_reflection, lod);
    let light_luma = dot(lighting, vec3<f32>(0.2126, 0.7152, 0.0722));
    let light_scale = clamp(light_luma / max(environment.a, 0.0001), 0.0, 1.0);
    let nv = clamp(abs(dot(surface.specular_n, surface.v)) + 1e-5, 0.0, 1.0);
    let dfg = textureSampleLevel(environment_brdf, reflection_probe_sampler, vec2(surface.roughness, nv), 0.0).rg;
    return environment.rgb * light_scale * (surface.f0 * surface.ao * dfg.x + vec3<f32>(dfg.y));
}
// @djk-endsection

// @djk-section material_matches_planar_plane
fn material_matches_planar_plane(selected_plane: vec4<f32>) -> bool {
    let material_len2 = dot(material.planar_plane.xyz, material.planar_plane.xyz);
    if (material_len2 <= 0.5) {
        return false;
    }
    let material_n = normalize(material.planar_plane.xyz);
    let selected_n = normalize(selected_plane.xyz);
    let alignment = dot(material_n, selected_n);
    let plane_delta = select(
        abs(material.planar_plane.w + selected_plane.w),
        abs(material.planar_plane.w - selected_plane.w),
        alignment >= 0.0
    );
    return abs(alignment) > 0.999 && plane_delta < 2.0;
}
// @djk-endsection

// @djk-section planar_slot_for_surface
fn planar_slot_for_surface(input: VertexOut, promoted_environment: bool) -> i32 {
    if (!ENABLE_PLANAR_REFLECTIONS || planar_reflection.viewport.z <= 0.5) {
        return -1;
    }
    let active_count = min(u32(planar_reflection.viewport.z + 0.5), 4u);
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
            // The CPU selected strictly planar tcGen environment faces. Match
            // the actual fragment plane so coarse/FULL PVS sub-batches can use
            // the same slot without depending on batch identity.
            let selected_n = normalize(selected_plane.xyz);
            let distance_to_plane = abs(dot(selected_n, input.world_position) + selected_plane.w);
            if (distance_to_plane < 0.5) {
                return i32(slot);
            }
        } else if (material_matches_planar_plane(selected_plane)) {
            return i32(slot);
        }
    }
    return -1;
}

fn load_planar_texel(pixel: vec2<i32>, maximum: vec2<i32>, slot: i32) -> vec4<f32> {
    return textureLoad(
        planar_reflection_texture,
        clamp(pixel, vec2<i32>(0), maximum),
        slot,
        0
    );
}

fn sample_planar_reflection(
    fragment_position: vec2<f32>,
    slot: i32,
    soften_environment: bool
) -> vec4<f32> {
    let dimensions_u = textureDimensions(planar_reflection_texture);
    let dimensions = vec2<f32>(f32(dimensions_u.x), f32(dimensions_u.y));
    let main_viewport = max(planar_reflection.viewport.xy, vec2<f32>(1.0));
    let pixel = vec2<i32>(floor(fragment_position * dimensions / main_viewport));
    let maximum = vec2<i32>(
        max(i32(dimensions_u.x) - 1, 0),
        max(i32(dimensions_u.y) - 1, 0)
    );
    let center = load_planar_texel(pixel, maximum, slot);
    if (!soften_environment) {
        return center;
    }

    // Promoted environment stages should read as rough polished material, not
    // a literal mirror. Use the existing linear sampler as a wide five-tap
    // filter. At the quarter-resolution environment target a 3-texel radius is
    // roughly a 12-pixel full-resolution footprint, while retaining only five
    // reflection samples per fragment. Authored mirrors keep the exact texel
    // path above.
    let uv = clamp(
        fragment_position / main_viewport,
        vec2<f32>(0.0),
        vec2<f32>(1.0)
    );
    let texel = 1.0 / max(dimensions, vec2<f32>(1.0));
    let radius = texel * 3.0;
    let softened =
        textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv, slot, 0.0) * 0.36
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv + vec2<f32>(radius.x, 0.0), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv - vec2<f32>(radius.x, 0.0), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv + vec2<f32>(0.0, radius.y), slot, 0.0) * 0.16
        + textureSampleLevel(planar_reflection_texture, planar_reflection_sampler, uv - vec2<f32>(0.0, radius.y), slot, 0.0) * 0.16;
    return vec4<f32>(softened.rgb * 0.90, softened.a);
}
// @djk-endsection
