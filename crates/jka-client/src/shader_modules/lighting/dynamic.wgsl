// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section local_light_surface_scale
fn local_light_surface_scale(light: PointLight) -> f32 {
    if (light.shadow.y < 0.0) {
        return 0.318309886; // Unreal's Diffuse_Lambert, 1 / PI.
    }
    if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
        return 1.0;
    }
    if (ENABLE_CLUSTERED_LITE_DLIGHTS && light.shadow.w >= 0.5) {
        return 2.20;
    }
    return 0.35;
}

fn transient_vertex_dlight(world_position: vec3<f32>, world_normal: vec3<f32>) -> vec3<f32> {
    if (!ENABLE_VERTEX_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return vec3<f32>(0.0);
    }
    let start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let end = min(lighting_settings.values.y, start + 32u);
    let normal = normalize(world_normal);
    var result = vec3<f32>(0.0);
    for (var i = start; i < end; i += 1u) {
        let light = dynamic_lights[i];
        if (light.shadow.w < 0.5) { continue; }
        let delta = light.position_radius.xyz - world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light <= 0.0001 || distance_to_light >= radius) { continue; }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        if (ndotl <= 0.0) { continue; }
        let emission_visibility = emitter_visibility(light, light_direction);
        if (emission_visibility <= 0.0) { continue; }
        if (light.shadow.y < 0.0) {
            result += light.color_intensity.rgb * light.color_intensity.a
                * local_light_attenuation(light, distance_to_light) * ndotl * local_light_surface_scale(light);
            continue;
        }
        let falloff = max(1.0 - distance_to_light / radius, 0.0);
        result += light.color_intensity.rgb * light.color_intensity.a
            * (falloff * falloff) * ndotl * emission_visibility * 2.20;
    }
    return result;
}
// @djk-endsection

// @djk-section cluster_for_fragment
fn cluster_for_fragment(input: VertexOut) -> ClusterRecord {
    let width = max(lighting_settings.values.z, 1u);
    let height = max(lighting_settings.values.w, 1u);
    let tile_x = min(u32(input.clip_position.x / f32(width) * f32(CLUSTER_X)), CLUSTER_X - 1u);
    let tile_y = min(u32(input.clip_position.y / f32(height) * f32(CLUSTER_Y)), CLUSTER_Y - 1u);
    let depth = max(distance(camera.camera_pos_time.xyz, input.world_position), CLUSTER_NEAR);
    let z_fraction = clamp(
        log(depth / CLUSTER_NEAR) / log(CLUSTER_FAR / CLUSTER_NEAR),
        0.0,
        0.999999
    );
    let slice = min(u32(z_fraction * f32(CLUSTER_Z)), CLUSTER_Z - 1u);
    let cluster_index = slice * CLUSTER_X * CLUSTER_Y + tile_y * CLUSTER_X + tile_x;
    return light_clusters[cluster_index];
}
// @djk-endsection

// @djk-section direct_light_source_enabled
fn direct_light_source_enabled(light: PointLight) -> bool {
    if light.shape.w < -0.5 {return false;}
    if light.shape.w > 0.5 { return true; }
    let is_area_light = light.emitter.w >= 0.5 && light.emitter.w < 2.5;
    if (is_area_light) {
        return ENABLE_AREA_LIGHTS;
    }
    if (ENABLE_POINT_LIGHTS) {
        // Source-map lights use Forward+ even when runtime dlights use Legacy/Vertex.
        // Keep transient lights exclusively on those cheaper paths to avoid doubling.
        if (ENABLE_MAP_LIGHT_SIMULATION
            && (ENABLE_LEGACY_DLIGHTS || ENABLE_VERTEX_DLIGHTS)
            && light.shadow.w >= 0.5) {
            return false;
        }
        return true;
    }
    if (ENABLE_CLUSTERED_LITE_DLIGHTS) {
        return light.shadow.w >= 0.5;
    }
    return false;
}
// @djk-endsection

// @djk-section dynamic_light_debug_enabled
fn dynamic_light_debug_enabled() -> bool {
    // feature_flags.z low byte is the normal point-light/cluster mode. Bit 8 is
    // a session-only receiver diagnostic flag so the uniform ABI stays stable.
    // Callers test ENABLE_DYNAMIC_LIGHT_DEBUG first so the branch folds away.
    return (lighting_settings.feature_flags.z & 0x100u) != 0u;
}

fn runtime_dynamic_light_debug(input: VertexOut) -> vec3<f32> {
    if (camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return vec3<f32>(0.0);
    }

    // Runtime/transient Vertex lighting is already accumulated in the vertex
    // output. Legacy runtime lights are drawn by their late additive pass. In
    // both modes we can still inspect shader-promoted area emitters through the
    // clustered list, because those are static geometry sources rather than
    // RE_AddLightToScene-style transient lights.
    var result = vec3<f32>(0.0);
    if (ENABLE_VERTEX_DLIGHTS) {
        result += input.vertex_dlight;
    }

    let cluster_sources = ENABLE_AREA_LIGHTS
        || (!ENABLE_VERTEX_DLIGHTS && !ENABLE_LEGACY_DLIGHTS
            && (ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS));
    if (!cluster_sources) {
        return result;
    }

    let cluster = cluster_for_fragment(input);
    let normal = normalize(input.world_normal);
    for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        let is_area = light.emitter.w >= 0.5 && light.emitter.w < 2.5;
        // Debug means "show the active direct-local light result", not only
        // transient FX. In Vertex/Legacy modes runtime dlights are already
        // supplied by their mode-specific path, so the clustered side contributes
        // only active area emitters (authored q3map or shader-promoted). In
        // Clustered/Forward+/RT the GPU list already contains exactly the source
        // classes enabled by the current settings.
        let debug_source = select(true, is_area, ENABLE_VERTEX_DLIGHTS || ENABLE_LEGACY_DLIGHTS);
        if (!debug_source || !direct_light_source_enabled(light)) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light <= 0.0001 || distance_to_light >= radius) {
            continue;
        }
        if (quad_light(light)) {
            let form_factor = quad_light_form_factor(light, input.world_position, normal);
            if (form_factor > 0.0) {
                result += light.color_intensity.rgb * quad_light_radiance(light, distance_to_light) * form_factor
                    * local_light_shadow_rgb(light, input.world_position, normal);
            }
            continue;
        }
        let light_direction = delta / distance_to_light;
        let ndotl = max(dot(normal, light_direction), 0.0);
        if (ndotl <= 0.0) {
            continue;
        }
        let emission = emitter_visibility(light, light_direction);
        if (emission <= 0.0) {
            continue;
        }
        let shadow = local_light_shadow_rgb(light, input.world_position, normal);
        let attenuation = local_light_attenuation(light, distance_to_light);
        result += light.color_intensity.rgb
            * light.color_intensity.a
            * attenuation
            * emission
            * shadow
            * ndotl
            * local_light_surface_scale(light);
    }
    return result;
}
fn legacy_dynamic_light(input: VertexOut) -> LegacyDynamicLighting {
    var result: LegacyDynamicLighting;
    result.diffuse_factor = vec3<f32>(0.0);
    result.wet_specular = vec3<f32>(0.0);
    if (!ENABLE_LEGACY_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return result;
    }

    let transient_start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let transient_count = min(lighting_settings.values.y - transient_start, 32u);
    if (transient_count == 0u) { return result; }

    // OpenJK prunes runtime dlights at BSP-surface granularity before the
    // expensive projected-light work. Surface identity arrives as a normal flat
    // vertex attribute so this remains portable on backends without WGSL
    // primitive_index support. Unknown/procedural geometry keeps the conservative
    // all-lights fallback.
    // The authored-surface mask was fetched in the vertex stage and arrives
    // flat, so unlit surfaces avoid a storage-buffer read in every fragment.
    let dlight_bits = input.legacy_dlight_bits;
    if (dlight_bits == 0u) { return result; }

    // Preserve the existing Legacy/JKA projected-light response exactly. The
    // surface mask only removes lights that OpenJK-style coarse culling proved
    // cannot touch this surface; it does not change the per-triangle light math.
    let dp_x = dpdx(input.world_position);
    let dp_y = dpdy(input.world_position);
    let plane_cross = cross(dp_x, dp_y);
    let plane_len_sq = dot(plane_cross, plane_cross);
    if (plane_len_sq < 1.0e-10) { return result; }
    var plane_normal = plane_cross * inverseSqrt(plane_len_sq);
    if (dot(plane_normal, input.world_normal) < 0.0) {
        plane_normal = -plane_normal;
    }

    for (var bit = 0u; bit < transient_count; bit += 1u) {
        if ((dlight_bits & (1u << bit)) == 0u) { continue; }
        let light = dynamic_lights[transient_start + bit];
        if (light.shadow.w < 0.5) { continue; }

        let radius = max(light.position_radius.w, 1.0);
        let radius_sq = radius * radius;
        let delta = light.position_radius.xyz - input.world_position;
        if (light.shadow.y < 0.0) {
            let distance = length(delta);
            if (distance > 1.0e-5) {
                let ndotl = max(dot(normalize(input.world_normal), delta / distance), 0.0);
                result.diffuse_factor += light.color_intensity.rgb * light.color_intensity.a
                    * local_light_attenuation(light, distance) * ndotl * local_light_surface_scale(light);
            }
            continue;
        }
        let plane_distance = dot(plane_normal, delta);
        if (plane_distance <= 0.0 || plane_distance >= radius) { continue; }

        let projected_radius_sq = max(radius_sq - plane_distance * plane_distance, 1.0e-4);
        let planar_distance_sq = max(dot(delta, delta) - plane_distance * plane_distance, 0.0);
        let radial_sq = planar_distance_sq / projected_radius_sq;
        if (radial_sq >= 1.0) { continue; }
        let x = 1.0 - radial_sq;
        let blob = x * x * (3.0 - 2.0 * x);
        let plane_modulate = max(1.0 - (plane_distance * plane_distance) / radius_sq, 0.0);
        let distance_to_light = length(delta);
        if (distance_to_light <= 1.0e-5) { continue; }
        let emission_visibility = emitter_visibility(light, delta / distance_to_light);
        if (emission_visibility <= 0.0) { continue; }
        result.diffuse_factor += light.color_intensity.rgb
            * light.color_intensity.a
            * plane_modulate
            * blob
            * emission_visibility
            * 0.225;
    }
    return result;
}

// OpenJK ProjectDlightTexture2 projects a small radial dlight image onto the
// receiving triangle after the normal material stages. DinurdoJK keeps the
// same operation in a dedicated depth-equal pass, but evaluates the projection
// directly instead of re-running the entire material shader twice.
//
// This is the exact procedural fallback generated by OpenJK's
// R_CreateDlightImage when gfx/2d/dlight is unavailable: a 16x16 centered
// inverse-square blob, sampled with the same clamp + linear-filter semantics.
fn openjk_dlight_fallback_texel(coord: vec2<i32>) -> f32 {
    let x = f32(clamp(coord.x, 0, 15));
    let y = f32(clamp(coord.y, 0, 15));
    let dx = 7.5 - x;
    let dy = 7.5 - y;
    let distance_sq = max(dx * dx + dy * dy, 1.0e-6);
    var value = 4000.0 / distance_sq;
    if (value > 255.0) {
        value = 255.0;
    } else if (value < 75.0) {
        value = 0.0;
    }
    return value * (1.0 / 255.0);
}

fn sample_openjk_dlight_fallback(uv: vec2<f32>) -> f32 {
    let clamped_uv = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
    // OpenGL/WebGPU normalized linear sampling addresses texel centers at
    // (n + 0.5) / size. Reconstruct that filtering explicitly so this helper
    // does not require another sampled-texture binding in the hot world layout.
    let texel = clamped_uv * 16.0 - vec2<f32>(0.5);
    let base = vec2<i32>(i32(floor(texel.x)), i32(floor(texel.y)));
    let frac_part = fract(texel);
    let a = openjk_dlight_fallback_texel(base);
    let b = openjk_dlight_fallback_texel(base + vec2<i32>(1, 0));
    let c = openjk_dlight_fallback_texel(base + vec2<i32>(0, 1));
    let d = openjk_dlight_fallback_texel(base + vec2<i32>(1, 1));
    return mix(mix(a, b, frac_part.x), mix(c, d, frac_part.x), frac_part.y);
}

fn openjk_projected_dlight_contribution(input: VertexOut) -> vec3<f32> {
    if (!ENABLE_LEGACY_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return vec3<f32>(0.0);
    }

    let transient_start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let transient_count = min(lighting_settings.values.y - transient_start, 32u);
    let dlight_bits = input.legacy_dlight_bits;
    if (transient_count == 0u || dlight_bits == 0u) {
        return vec3<f32>(0.0);
    }

    // ProjectDlightTexture2 derives a plane per triangle, rejects back-facing
    // triangles, and projects the radial dlight image into that plane. Fragment
    // derivatives recover the same constant triangle plane without rebuilding
    // the authored material shader.
    let dp_x = dpdx(input.world_position);
    let dp_y = dpdy(input.world_position);
    let plane_cross = cross(dp_x, dp_y);
    let plane_len_sq = dot(plane_cross, plane_cross);
    if (plane_len_sq < 1.0e-10) {
        return vec3<f32>(0.0);
    }
    var plane_normal = plane_cross * inverseSqrt(plane_len_sq);
    if (dot(plane_normal, input.world_normal) < 0.0) {
        plane_normal = -plane_normal;
    }

    // ProjectDlightTexture2 modulates its projected blob by the usable diffuse
    // stage when one is present. DinurdoJK's isolated pass is already issued
    // from the opaque receiver batch, so binding 0 is that stage's image and
    // input.uv carries the stage's generated/authored coordinates.
    let diffuse = base_texel_linear(textureSample(base_texture, base_sampler, input.uv)).rgb;
    var contribution = vec3<f32>(0.0);

    for (var bit = 0u; bit < transient_count; bit += 1u) {
        if ((dlight_bits & (1u << bit)) == 0u) {
            continue;
        }
        let light = dynamic_lights[transient_start + bit];
        if (light.shadow.w < 0.5) {
            continue;
        }

        let radius = max(light.position_radius.w, 1.0);
        let radius_sq = radius * radius;
        let to_light = light.position_radius.xyz - input.world_position;
        if (light.shadow.y < 0.0) {
            let distance = length(to_light);
            if (distance > 1.0e-5) {
                let ndotl = max(dot(normalize(input.world_normal), to_light / distance), 0.0);
                contribution += diffuse * light.color_intensity.rgb * light.color_intensity.a
                    * local_light_attenuation(light, distance) * ndotl * local_light_surface_scale(light);
            }
            continue;
        }
        let plane_distance = dot(plane_normal, to_light);
        // OpenJK rejects backfaces and triangles whose plane is outside radius.
        if (plane_distance <= 0.0 || plane_distance >= radius) {
            continue;
        }

        let projected_radius_sq = radius_sq - plane_distance * plane_distance;
        if (projected_radius_sq <= 1.0e-6) {
            continue;
        }
        let planar = to_light - plane_normal * plane_distance;
        let planar_distance = length(planar);
        let projected_radius = sqrt(projected_radius_sq);
        if (planar_distance >= projected_radius) {
            continue;
        }

        // ProjectDlightTexture2 uses fac = 0.5 / projected_radius and centers
        // the dlight texture at (0.5, 0.5). The fallback image is radial, so its
        // orientation in the triangle plane is immaterial; only radius matters.
        let projected_texel_radius = 0.5 * planar_distance / projected_radius;
        let dlight_image = sample_openjk_dlight_fallback(
            vec2<f32>(0.5 + projected_texel_radius, 0.5)
        );
        if (dlight_image <= 0.0) {
            continue;
        }

        let plane_modulate = 1.0 - (plane_distance * plane_distance) / radius_sq;
        let distance_to_light = length(to_light);
        if (distance_to_light <= 1.0e-5) { continue; }
        let emission_visibility = emitter_visibility(light, to_light / distance_to_light);
        if (emission_visibility <= 0.0) { continue; }
        // Preserve DinurdoJK's existing Legacy source-strength calibration while
        // replacing only the expensive full-material subtraction. The spatial
        // projection and triangle-plane attenuation above are OpenJK's.
        contribution += diffuse
            * light.color_intensity.rgb
            * light.color_intensity.a
            * plane_modulate
            * dlight_image
            * emission_visibility
            * 0.225;
    }
    return contribution;
}

fn clustered_dynamic_light_legacy(input: VertexOut, weather: WeatherSurfaceResponse) -> LegacyDynamicLighting {
    var result: LegacyDynamicLighting;
    result.diffuse_factor = vec3<f32>(0.0);
    result.wet_specular = vec3<f32>(0.0);
    if (!(ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return result;
    }
    if baked_local_receiver(input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001)) { return result; }
    let cluster = cluster_for_fragment(input);
    let normal = normalize(input.world_normal);
    let specular_normal = weather_reflection_normal(normal, weather);
    let view_direction = normalize(camera.camera_pos_time.xyz - input.world_position);
    for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        let already_baked=local_light_already_baked(light,input);
        if already_baked && !(ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001)) { continue; }
        if (!direct_light_source_enabled(light)) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light >= radius || distance_to_light <= 0.0001) {
            continue;
        }
        let light_direction = delta / distance_to_light;
        if (quad_light(light)) {
            // Rectangle fixture: exact diffuse polygon integral (LTC identity).
            let form_factor = quad_light_form_factor(light, input.world_position, normal);
            if (form_factor <= 0.0) {
                continue;
            }
            let energy = light.color_intensity.rgb * quad_light_radiance(light, distance_to_light) * form_factor
                * local_light_shadow_rgb(light, input.world_position, normal);
            result.diffuse_factor += select(energy, vec3<f32>(0.0), already_baked);
            if (ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001)) {
                result.wet_specular += energy
                    * weather_light_specular(specular_normal, view_direction, light_direction, weather);
            }
            continue;
        }
        let ndotl = max(dot(normal, light_direction), 0.0);
        let emission_visibility = emitter_visibility(light, light_direction);
        // Every term below is scaled by the emitter facing, so a light that
        // faces away adds nothing: skip its shadow lookups.
        if (emission_visibility <= 0.0) {
            continue;
        }
        var energy = vec3<f32>(0.0);
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if (!q3map_fast_contribution_visible(light_scalar)) {
                continue;
            }
            let shadow_visibility = local_light_shadow_rgb(light, input.world_position, normal);
            energy = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            result.diffuse_factor += energy;
        } else {
            // Diffuse and wet specular both need a lit side; nothing reaches a
            // receiver facing away, so skip its shadow lookups too.
            if (ndotl <= 0.0) {
                continue;
            }
            let shadow_visibility = local_light_shadow_rgb(light, input.world_position, normal);
            let attenuation = local_light_attenuation(light, distance_to_light);
            energy = light.color_intensity.rgb
                * light.color_intensity.a
                * attenuation
                * emission_visibility
                * shadow_visibility;
            result.diffuse_factor += select(energy * ndotl * local_light_surface_scale(light),vec3(0.0),already_baked);
        }
        if (ENABLE_WEATHER_SURFACE && (weather.wetness > 0.001 || weather.puddle > 0.001) && ndotl > 0.0) {
            result.wet_specular += energy
                * weather_light_specular(specular_normal, view_direction, light_direction, weather);
        }
    }
    return result;
}
// @djk-endsection

// @djk-section clustered_dynamic_light_pbr
fn clustered_dynamic_light_pbr(
    input: VertexOut,
    albedo: vec3<f32>,
    uv: vec2<f32>,
    weather: WeatherSurfaceResponse,
    shared_frame: mat3x3<f32>,
    shared_surface: PbrSurface,
) -> vec3<f32> {
    if (!(ENABLE_POINT_LIGHTS || ENABLE_CLUSTERED_LITE_DLIGHTS || ENABLE_AREA_LIGHTS) || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return vec3<f32>(0.0);
    }
    if baked_local_receiver(input) && (lighting_settings.baked_sun_debug_mode.w & 2u) != 0u && !dynamic_light_debug_enabled() {
        return vec3<f32>(0.0);
    }
    let cluster = cluster_for_fragment(input);
    let surface = pbr_surface_for_path(input, albedo, uv, weather, shared_frame, shared_surface);
    let n = surface.n;
    let v = surface.v;
    var illumination = vec3<f32>(0.0);
    for (var i = 0u; i < min(cluster.count, 64u); i += 1u) {
        let light = dynamic_lights[cluster.indices[i]];
        if local_light_already_baked(light,input) { continue; }
        if (!direct_light_source_enabled(light)) {
            continue;
        }
        let delta = light.position_radius.xyz - input.world_position;
        let distance_to_light = length(delta);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light >= radius || distance_to_light <= 0.0001) {
            continue;
        }
        if (quad_light(light)) {
            // Rectangle fixture: exact diffuse polygon integral (LTC identity),
            // diffuse like the q3map branch below.
            let form_factor = quad_light_form_factor(light, input.world_position, n);
            if (form_factor > 0.0) {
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
        if (emission_visibility <= 0.0) {
            continue;
        }
        if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
            let surface_angle = q3map_surface_angle(light, ndotl);
            let light_scalar = q3map_light_scalar(light, distance_to_light, surface_angle);
            if (!q3map_fast_contribution_visible(light_scalar)) {
                continue;
            }
            let shadow_visibility = local_light_shadow_rgb(light, input.world_position, n);
            // A compiled lightmap is diffuse irradiance modulation, not a runtime
            // microfacet light. Keep source-map q3map lights out of the PBR BRDF.
            let radiance = light.color_intensity.rgb
                * light_scalar
                * emission_visibility
                * shadow_visibility;
            illumination += albedo * radiance;
            continue;
        }
        if (ndotl <= 0.0) {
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

// Resource fetch, culling, q3map branch and shadow sampling remain in caller.
fn evaluate_clustered_pbr_value(
    surface: PbrSurface, h: vec3<f32>, l: vec3<f32>, albedo: vec3<f32>,
    radiance: vec3<f32>, ndotl: f32, already_baked: bool,
) -> vec3<f32> {
    let specular_n = surface.specular_n;
    let v = surface.v;
    let ndf = distribution_ggx(specular_n, h, surface.roughness);
    let g = geometry_smith(specular_n, v, l, surface.roughness);
    let f = fresnel_schlick(max(dot(h, v), 0.0), surface.f0);
    let spec_ndotl = max(dot(specular_n, l), 0.0);
    let denominator = max(4.0 * max(dot(specular_n, v), 0.0) * max(spec_ndotl, 1e-4), 1e-4);
    let specular = (ndf * g / denominator) * f;
    let kd = (vec3<f32>(1.0) - f) * (1.0 - surface.metallic);
    let diffuse = kd * albedo / 3.14159265359;
    return select(diffuse * radiance * ndotl,vec3(0.0),already_baked) + specular * radiance * spec_ndotl;
}
// @djk-endsection
