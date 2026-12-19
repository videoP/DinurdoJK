// BSP surface family. Route selectors are resolved by build-time composition,
// not by Slang or GPU execution. Keep the existing arithmetic and ordering.
// Private-only code is injected from the Ninja repository, never stored here.
// @djk-if enhanced
float4 shade_surface(VertexOut vertex, bool front) {
// @djk-else
float4 shade_surface(VertexOut vertex) {
// @djk-endif
    var input = vertex;
    twPrepare(input.world_position);
// @djk-if lean
    if ((ENABLE_PLANAR_REFLECTIONS && dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.5
        && dot(camera.clip_plane.xyz, input.world_position) + camera.clip_plane.w < 0.0)) {
        discard;
    }
// @djk-endif
    // Classic render flags and snow material preparation.
    let classic_flags = djk_select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let classic_fullbright = (classic_flags & CLASSIC_FULLBRIGHT) != 0u;
    let classic_vertex_light = (classic_flags & CLASSIC_VERTEX_LIGHT) != 0u;
    let classic_lightmap_only = (classic_flags & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let ninja_snow = ENABLE_SURFACE_DEFORMATION && !classic_lightmap_only &&
        ninja_snow_receiver_active(input.shell_kind, material_flags_w(), material_tc_gen(), material_flags());
    var snow = djk_make_NinjaSnowShading(float3(1.0), input.world_normal, 1.0);
    if ((ninja_snow)) {
        snow = ninja_snow_material(input.world_position, input.world_normal, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
        input.world_normal = snow.normal;
    }
    let explicit_lightmap_stage = (material_flags() & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    let has_lightmap = (material_flags() & MATERIAL_FLAG_HAS_LIGHTMAP) != 0u;
    let opaque_stage = (material_flags() & MATERIAL_FLAG_OPAQUE_STAGE) != 0u;
    let vertex_baked_pbr = opaque_stage && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u;
// @djk-if enhanced
    if ((ENABLE_PLANAR_REFLECTIONS && dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.5
        && dot(camera.clip_plane.xyz, input.world_position) + camera.clip_plane.w < 0.0)) {
        discard;
    }
// @djk-endif
    // Authored stage color, RGB/alpha generators and baked sky overlay.
    let encoded_tint = uses_legacy_constant_tint(material.header.w);
    var stage_color = float4(djk_select(material.color.rgb, float3(1.0), encoded_tint), material.color.a);
    if (((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u)) {
        stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a);
    } else if (((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u)) {
        stage_color = float4(
            stage_color.rgb * (float3(1.0) - input.color.rgb),
            stage_color.a);
    }
    if (((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * input.color.a;
    } else if (((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u)) {
        stage_color.a = stage_color.a * (1.0 - input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
// @djk-if enhanced
    if (((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a); }
// @djk-endif
// @djk-if lean
    if (((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u)) { stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a); }
// @djk-endif
    // Planar reflection admission and debug visualization.
    let authored_planar = ENABLE_PLANAR_REFLECTIONS && (material_flags() & MATERIAL_FLAG_PLANAR_REFLECTION) != 0u;
    let tcgen_environment = material_tc_gen() == 3u;
    let environment_mode = ENABLE_PLANAR_REFLECTIONS && planar_reflection.viewport.w > 0.5;
    let authored_environment_effect = (material_flags_w() & MATERIAL_FLAG_AUTHORED_ENVIRONMENT) != 0u;
    let promoted_environment = tcgen_environment && environment_mode && !authored_environment_effect;
    let planar_candidate = authored_planar || promoted_environment;
    let planar_debug_surface = (material_flags() & MATERIAL_FLAG_PLANAR_DEBUG) != 0u || promoted_environment;
    var planar_debug_mode = 0u;
    if ((ENABLE_PLANAR_DEBUG)) {
        planar_debug_mode = uint(planar_reflection.debug.x + 0.5);
    }
    var planar_slot = -1;
    if ((ENABLE_PLANAR_REFLECTIONS)) {
        planar_slot = planar_slot_for_surface(input, promoted_environment);
    }
    let selected_plane = planar_slot >= 0;
    if ((planar_debug_mode == 1u && planar_debug_surface)) {
        let candidate_color = djk_select(
            float3(1.0, 0.45, 0.05),
            float3(0.05, 0.85, 1.0),
            authored_planar
        );
        return float4(candidate_color, 1.0);
    }
    if ((planar_debug_mode == 2u && planar_debug_surface)) {
        let selection_color = djk_select(
            float3(0.95, 0.05, 0.08),
            float3(0.05, 1.0, 0.18),
            selected_plane
        );
        return float4(selection_color, 1.0);
    }
    // Determine which PBR consumers need the material and tangent frame.
    let has_pbr_brdf_map = ninja_snow || (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    let static_pbr_path = ENABLE_DELUXE
        && has_pbr_brdf_map
        && classic_flags == 0u
        && (((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0) || vertex_baked_pbr);
    let reflection_pbr_path = (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u;
// @djk-if generated
    let gi_pbr_path = ENABLE_VOXEL_GI && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u;
// @djk-else
    let gi_pbr_path = (ENABLE_VOXEL_GI || ENABLE_CACHED_WORLD_GI) && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u;
// @djk-endif
// @djk-if irradiance
    let irradiance_pbr_path = ENABLE_IRRADIANCE_VOLUME
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u;
// @djk-endif
    let dynamic_pbr_path = has_pbr_brdf_map
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && (ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS);
    let needs_pbr_surface = ENABLE_PBR
// @djk-if irradiance
        && (static_pbr_path || reflection_pbr_path || gi_pbr_path || irradiance_pbr_path || dynamic_pbr_path);
// @djk-else
        && (static_pbr_path || reflection_pbr_path || gi_pbr_path || dynamic_pbr_path);
// @djk-endif
    // Material texture evaluation, wake distortion and detail texture.
    let wake_slope = vanilla_wake_slope(input.world_position, material_flags_w(), material_flags(), material_tc_gen());
    input.world_normal = vanilla_wake_normal(input.world_normal, wake_slope);
    var shared_frame = float3x3(
        float3(1.0, 0.0, 0.0),
        float3(0.0, 1.0, 0.0),
        float3(0.0, 0.0, 1.0)
    );
    let needs_shared_frame = (ENABLE_POM && (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) != 0u)
        || (needs_pbr_surface && (material_flags() & MATERIAL_FLAG_NORMAL_MAP) != 0u);
    if ((PBR_SHARED_TANGENT_FRAME && needs_shared_frame)) {
        shared_frame = cotangent_frame(input);
    }
// @djk-if enhanced
    let surface_uv = vanilla_wake_uv(parallax_uv(input, shared_frame), wake_slope);
// @djk-else
    var surface_uv = input.uv;
    if ((ENABLE_POM)) {
        surface_uv = parallax_uv(input, shared_frame);
    }
    surface_uv = vanilla_wake_uv(surface_uv, wake_slope);
// @djk-endif
    var source_sample = textureSample(base_texture, base_sampler, surface_uv);
    if ((ENABLE_DETAIL_TEXTURES && (material_flags_w() & MATERIAL_FLAG_DETAIL) != 0u)) {
        var detail_weight = 1.0;
        if ((pbr_settings.deluxe.z > 0.5)) {
            let fade_distance = max(pbr_settings.deluxe.w, 1.0);
            let to_surface = input.world_position - camera.camera_pos_time.xyz;
            let distance_ratio_sq = dot(to_surface, to_surface) / (fade_distance * fade_distance);
            let far_weight = clamp(distance_ratio_sq * distance_ratio_sq, 0.0, 1.0);
            detail_weight = 1.0 - far_weight;
        }
        if ((detail_weight > 0.0)) {
            let detail_linear = textureSample(
                detail_texture,
                detail_sampler,
                surface_uv * 8.0
            ).rgb;
            let lo = detail_linear * 12.92;
            let hi = 1.055 * pow(max(detail_linear, float3(0.0)), float3(1.0 / 2.4)) - 0.055;
            let detail_encoded = djk_select(lo, hi, detail_linear > float3(0.0031308));
            let detail_factor = detail_encoded * 2.0;
            let faded_detail_factor = lerp(float3(1.0), detail_factor, detail_weight);
            source_sample = float4(source_sample.rgb * faded_detail_factor, source_sample.a);
        }
    }
    var authored_portal_sample = float4(0.0);
    var authored_portal_sampled = false;
    if ((planar_candidate && selected_plane)) {
        let debug_raw = planar_debug_mode == 4u || planar_debug_mode == 5u;
        let reflected = sample_planar_reflection(
            input.clip_position.xy,
            planar_slot,
            promoted_environment && !debug_raw
        );
        if ((debug_raw)) {
            return float4(reflected.rgb, 1.0);
        }
        if ((promoted_environment)) {
            let blended_environment = (material_flags() & MATERIAL_FLAG_BLENDED_ENVIRONMENT) != 0u;
            let response = djk_select(
                float3(1.0),
                source_sample.rgb,
                blended_environment
            );
            source_sample = float4(reflected.rgb * response, source_sample.a);
        } else if ((authored_planar && (material_flags_w() & (MATERIAL_FLAG_PLANAR_SRC_ALPHA | MATERIAL_FLAG_PLANAR_ONE_MINUS_SRC_ALPHA)) != 0u)) {
            authored_portal_sample = reflected;
            authored_portal_sampled = true;
        } else {
            source_sample = reflected;
        }
    } else if (((planar_debug_mode == 4u || planar_debug_mode == 5u) && planar_debug_surface)) {
        return float4(0.95, 0.05, 0.75, 1.0);
    }
    let explicit_lightmap_flux = source_sample.a;
    if ((explicit_lightmap_stage)) { source_sample.a = 1.0; }
    if ((explicit_lightmap_stage)) {
        if ((classic_fullbright || (classic_vertex_light && classic_lightmap_only))) {
            source_sample = float4(1.0);
        } else if ((classic_vertex_light)) {
            source_sample = float4(input.color.rgb, source_sample.a);
        }
    }
    if ((classic_lightmap_only && has_lightmap
        && !explicit_lightmap_stage
        && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u)) {
        if ((opaque_stage)) {
            source_sample = float4(1.0);
            stage_color = float4(1.0);
        } else {
            discard;
        }
    }
    let relight_explicit = ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && explicit_lightmap_stage && input.lightmap_uv.x >= 0.0;
    let relight_vertex_overlay = ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_VERTEX_OVERLAY) != 0u && !explicit_lightmap_stage;
    let relight_vertex_lit = (ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u
        && !explicit_lightmap_stage) || relight_vertex_overlay;
    if ((relight_explicit || relight_vertex_lit)) {
        let baked = light_bsp_surface(djk_select(input.color.rgb, source_sample.rgb, relight_explicit),
            djk_select(0.0, explicit_lightmap_flux, relight_explicit), input);
        if ((lighting_settings.baked_sun_debug_mode.x != 0u)) {
            return float4(baked, djk_select(stage_color.a, source_sample.a, relight_explicit));
        }
        if ((relight_explicit)) {
            source_sample = float4(baked, djk_select(source_sample.a, 1.0, input.baked_sun_fit.z == 4.0 || composed_lightmap_receiver(input)));
        } else {
            stage_color = float4(material.color.rgb * baked, stage_color.a);
        }
    }
    // Tidewater: authored light only; explicit/vertex relight is handled in light_bsp_surface.
    if (ENABLE_TIDEWATER_LIGHTING && classic_flags == 0u && !relight_explicit && !relight_vertex_lit) {
        if (explicit_lightmap_stage && input.lightmap_uv.x >= 0.0) {
            source_sample.rgb *= twDirect(input.world_position, input.world_normal);
        } else if (!explicit_lightmap_stage && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX)
            && (material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) == 0u && !vertex_baked_pbr) {
            stage_color.rgb *= twDirect(input.world_position, input.world_normal);
        }
    }
    // Blue Water cloud shadows darken the surface's light once: its explicit
    // $lightmap stage or its vertex lighting (the implicit lightmap is below).
    if (ENABLE_FORWARD_CLOUD_SHADOWS && classic_flags == 0u) {
        let cloud_explicit = explicit_lightmap_stage && input.lightmap_uv.x >= 0.0;
        let cloud_vertex = !explicit_lightmap_stage && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u
            && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u;
        if (cloud_explicit || cloud_vertex) {
            let cloud = forward_cloud_gain(input.world_position, input.world_normal);
            if (cloud_explicit) {
                source_sample = float4(source_sample.rgb * cloud, source_sample.a);
            } else {
                stage_color = float4(stage_color.rgb * cloud, stage_color.a);
            }
        }
    }
    // Sunlight reflected by the water below (water_caustics.slang) adds to the
    // same light: the explicit $lightmap stage or the vertex lighting.
    if (ENABLE_WATER_CAUSTICS && classic_flags == 0u) {
        let caustic_explicit = explicit_lightmap_stage && input.lightmap_uv.x >= 0.0;
        let caustic_vertex = !explicit_lightmap_stage && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u
            && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u;
        if (caustic_explicit || caustic_vertex) {
            let caustic = water_caustic_light(input.world_position, input.world_normal);
            if (caustic_explicit) {
                source_sample = float4(source_sample.rgb + caustic, source_sample.a);
            } else {
                stage_color = float4(stage_color.rgb + caustic, stage_color.a);
            }
        }
    }
    float4 base = (float4)0;
    if ((encoded_modulation_stage() && !relight_vertex_lit)) {
        base = legacy_encoded_modulate(source_sample, stage_color);
    } else {
        base = legacy_constant_sample(base_texel_linear(source_sample), material.color.rgb, encoded_tint) * stage_color;
    }
    if (ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_SKY_OVERLAY) != 0u
        && (lighting_settings.baked_sun_debug_mode.w & (1u << 7u)) != 0u
        && input.lightmap_uv.x >= 0.0 && !relight_vertex_lit) {
        base = float4(base.rgb * relit_environment_overlay_gain(input.lightmap_uv, input.world_position, input.world_normal), base.a);
    }
    if ((ninja_snow)) { base = ninja_snow_apply_albedo(base, snow); }
    let mask_alpha = djk_select(base.a, source_sample.a * material.color.a,
        (material_flags() & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if ((ENABLE_ALPHA_TEST && material_alpha_rejects(mask_alpha))) {
        discard;
    }
    if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        if ((!opaque_stage)) {
            discard;
        }
        var debug_light = float3(0.0);
        if (((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)) {
            debug_light = runtime_dynamic_light_debug(input);
        }
        return float4(float3(0.035) + debug_light, base.a);
    }
// @djk-if enhanced
    let weather = weather_surface_response(input);
// @djk-else
    WeatherSurfaceResponse weather = (WeatherSurfaceResponse)0;
    if ((ENABLE_WEATHER_SURFACE)) {
        weather = weather_surface_response(input);
    }
// @djk-endif
    let wetness = weather.wetness;
    let puddle = weather.puddle;
    var weather_debug_mode = 0u;
    if ((ENABLE_WEATHER_SURFACE)) {
        weather_debug_mode = uint(max(weather_surface.puddle.w, 0.0) + 0.5);
    }
    if ((ENABLE_WEATHER_SURFACE && weather_debug_mode != 0u)) {
        return float4(weather_surface_debug(input, weather, weather_debug_mode), 1.0);
    }
    if ((ENABLE_WEATHER_SURFACE && wetness > 0.001)) {
        base = float4(weather_wet_albedo(base.rgb, weather) * weather_ripple_relief(weather) * weather_water_depth_tint(weather), base.a);
    }
    let albedo_texel = base_texel_linear(source_sample).rgb;
    let raw_albedo = djk_select(albedo_texel, albedo_texel * snow.color_scale, ninja_snow && ninja_snow_composite_mode());
    let albedo = djk_select(base.rgb, raw_albedo * material.color.rgb, vertex_baked_pbr);
    let source_map_unbaked_receiver = ENABLE_SOURCE_MAP_WORLD
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u;
    if ((ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u)) {
        base = float4(albedo * lighting_settings.map_ambient.rgb * twAmbient(input.world_position, input.world_normal), base.a);
    }
    // Prepare PBR state for the selected lighting paths.
    var reflection_lighting = djk_select(stage_color.rgb, stage_color.rgb * material.color.rgb, encoded_tint);
// @djk-if enhanced
    var shared_pbr = default_pbr_surface(input, albedo, weather);
// @djk-else
    PbrSurface shared_pbr = (PbrSurface)0;
    if ((ENABLE_PBR)) {
        shared_pbr = default_pbr_surface(input, albedo, weather);
    }
// @djk-endif
    if ((PBR_SHARED_MATERIAL_EVAL && needs_pbr_surface)) {
        shared_pbr = evaluate_pbr_surface(input, albedo, surface_uv, weather, shared_frame);
    }
    if ((ninja_snow && ENABLE_PBR)) {
        shared_pbr.n = snow.normal;
        shared_pbr.specular_n = weather_reflection_normal(snow.normal, weather);
        shared_pbr.roughness = weather_wet_roughness(snow.roughness, weather);
// @djk-if irradiance
    }
    if ((irradiance_pbr_path)) {
        var indirect_normal = normalize(input.world_normal);
        var diffuse_color = albedo;
        var diffuse_occlusion = 1.0;
        if ((ENABLE_PBR)) {
            let surface = pbr_surface_for_path(
                input,
                albedo,
                surface_uv,
                weather,
                shared_frame,
                shared_pbr
            );
            indirect_normal = surface.n;
            diffuse_color = diffuse_color * (1.0 - surface.metallic);
            diffuse_occlusion = surface.ao;
        }
        let probe = bevy_irradiance_volume_light(input.world_position, indirect_normal);
        base = float4(probe.irradiance * diffuse_color * diffuse_occlusion * twAmbient(input.world_position, indirect_normal), base.a);
// @djk-endif
    }
    // Authored lightmap and baked sunlight.
    if (((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0)) {
        let lightmap_sample = textureSample(lightmap_texture, lightmap_sampler, input.lightmap_uv);
        var lightmap_color = lightmap_sample.rgb;
        if ((classic_fullbright)) {
            lightmap_color = float3(1.0);
        } else if ((classic_vertex_light)) {
            lightmap_color = djk_select(input.color.rgb, float3(1.0), classic_lightmap_only);
        }
        if ((ENABLE_BAKED_SUN_RELIGHT && classic_flags == 0u
            && (material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) == 0u)) {
            lightmap_color = light_bsp_surface(lightmap_color, lightmap_sample.a, input);
            if ((lighting_settings.baked_sun_debug_mode.x != 0u)) {
                return float4(lightmap_color, base.a);
            }
        }
        else if (ENABLE_TIDEWATER_LIGHTING && classic_flags == 0u) {
            lightmap_color *= twDirect(input.world_position, input.world_normal);
        }
        if (ENABLE_FORWARD_CLOUD_SHADOWS && classic_flags == 0u) {
            lightmap_color *= forward_cloud_gain(input.world_position, input.world_normal);
        }
        if (ENABLE_WATER_CAUSTICS && classic_flags == 0u) {
            lightmap_color += water_caustic_light(input.world_position, input.world_normal);
        }
        if ((classic_lightmap_only)) {
            base = float4(lightmap_color, base.a);
        } else {
            base = float4(implicit_lightmap_rgb(base.rgb, lightmap_color), base.a);
        }
        reflection_lighting = lightmap_color;
        if ((ENABLE_PBR && ENABLE_DELUXE && has_pbr_brdf_map && classic_flags == 0u)) {
            let pbr_lightmap = djk_select(lightmap_color, legacy_rgb_decode(lightmap_color), (pbr_settings.values.w & 2u) != 0u);
            let baked = static_baked_pbr(input, albedo, surface_uv, pbr_lightmap, weather, shared_frame, shared_pbr);
            base = float4(rend2_baked_color(albedo, pbr_lightmap, baked.diffuse_factor, baked.specular, pbr_settings.values.w != 0u), base.a);
            reflection_lighting = baked.ibl_radiance;
        }
    }
    if ((ENABLE_PBR && ENABLE_DELUXE && has_pbr_brdf_map && classic_flags == 0u
        && vertex_baked_pbr && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u)) {
        let vertex_lighting = djk_select(input.color.rgb, legacy_rgb_decode(input.color.rgb), pbr_settings.values.w != 0u) * twDirect(input.world_position, input.world_normal);
        let baked = static_baked_pbr(input, albedo, surface_uv, vertex_lighting, weather, shared_frame, shared_pbr);
        base = float4(rend2_baked_color(albedo, vertex_lighting, baked.diffuse_factor, baked.specular, pbr_settings.values.w != 0u), base.a);
        reflection_lighting = baked.ibl_radiance;
    }
    if (((material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) != 0u)) {
        if ((ENABLE_BAKED_SUN_RELIGHT && (lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) != 0u)) {
            return float4(0.0, 0.0, 0.0, base.a);
        }
        return base;
    }
    if ((classic_lightmap_only && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && !has_lightmap)) {
        base = float4(djk_select(input.color.rgb, float3(1.0), classic_vertex_light), base.a);
    }
    // Ambient occlusion, sun shadow, reflection and dynamic receivers.
    if ((ENABLE_STATIC_BSP_AO && (camera.render_flags.y & 1u) != 0u && classic_flags == 0u
        && (material_tc_gen() == 1u || (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u || (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u))) {
// @djk-if enhanced
        let static_ao = static_ao_visibility(input.sky_dir_ao.w, input.ocean_uv_m);
// @djk-else
// @djk-if generated
        let static_ao = clamp(input.sky_dir_ao.w, 0.0, 1.0);
// @djk-else
        let static_ao = static_ao_visibility(input.sky_dir_ao.w, input.static_ao_uv);
// @djk-endif
// @djk-endif
        base = float4(base.rgb * static_ao, base.a);
    }
// @djk-if enhanced
    if ((ENABLE_PBR && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u)) {
// @djk-else
    if ((ENABLE_PBR && (lighting_settings.feature_flags.w & 256u) != 0u && (material_flags() & MATERIAL_FLAG_REFLECTION_PROBE) != 0u)) {
// @djk-endif
        base = float4(base.rgb + reflection_probe_specular(input, albedo, surface_uv, weather, shared_frame, shared_pbr, reflection_lighting), base.a);
    }
// @djk-if enhanced
    if (((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)) {
// @djk-if private
// @djk-private-before-sun
// @djk-endif
// @djk-else
    if ((ENABLE_CASCADED_SHADOWS && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)) {
// @djk-endif
        if (((!ENABLE_RUNTIME_CELESTIAL || lighting_settings.runtime_sun_radiance.w < 0.5) && !static_sun_lightmap_receiver(input))) {
        VertexOut tw_shadow_input = input;
        tw_shadow_input.world_position = twShadow(input.world_position, input.world_normal, input.clip_position.xy);
        let shadow_rgb = sun_shadow_transmission(tw_shadow_input, input.world_normal);
        let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
        let sun_facing = max(dot(normalize(input.world_normal), -light_direction), 0.0);
        let shadow_strength = shadow_settings.params.z * sun_facing;
        base = float4(base.rgb * (float3(1.0) - shadow_strength * (float3(1.0) - shadow_rgb)), base.a);
        }
// @djk-if enhanced
        if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 1.5)) {
            base = float4(base.rgb + voxel_probe_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
// @djk-else
    }
    if (((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u)) {
// @djk-endif
// @djk-if public_gi_debug
        if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) {
            if (cached_world_debug_mode() == 3u) return float4(cached_world_debug_coverage(input), base.a);
            return float4(cached_world_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
// @djk-endif
// @djk-if cached_gi
        if (ENABLE_CACHED_WORLD_GI && cached_world_grid().x != 0u) {
            base = float4(base.rgb + cached_world_indirect(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
        }
// @djk-endif
        if ((ENABLE_VERTEX_DLIGHTS)) {
            base = float4(base.rgb + albedo * input.vertex_dlight, base.a);
        }
        if ((ENABLE_LEGACY_DLIGHTS)) {
            let projected_lighting = legacy_dynamic_light(input);
            base = float4(base.rgb + albedo * projected_lighting.diffuse_factor, base.a);
        }
// @djk-if enhanced
        if (((material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u)) {
// @djk-else
// @djk-if explicit_lightmap
        if ((ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) && (material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u) {
            // Match Enhanced: add clustered lighting in the explicit lightmap stage.
// @djk-endif
// @djk-endif
// @djk-if explicit_lightmap
        } else if ((ENABLE_PBR && has_pbr_brdf_map)) {
// @djk-else
        if ((ENABLE_PBR && has_pbr_brdf_map)) {
// @djk-endif
            base = float4(base.rgb + clustered_dynamic_light_pbr(input, albedo, surface_uv, weather, shared_frame, shared_pbr), base.a);
// @djk-if enhanced
        } else {
// @djk-else
        } else if ((ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS)) {
// @djk-endif
            let legacy_lighting = clustered_dynamic_light_legacy(input, weather);
            base = float4(base.rgb + albedo * legacy_lighting.diffuse_factor + legacy_lighting.wet_specular, base.a);
        }
// @djk-if explicit_lightmap
// @djk-if enhanced
    } else if ((explicit_lightmap_stage && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u)) {
// @djk-else
    } else if ((ENABLE_POINT_LIGHTS || ENABLE_AREA_LIGHTS) && explicit_lightmap_stage && classic_flags == 0u
        && (material_flags_w() & MATERIAL_FLAG_DLIGHT_IN_LIGHTMAP) != 0u) {
// @djk-endif
// @djk-endif
// @djk-if explicit_lightmap
        let stage_light = clustered_dynamic_light_legacy(input, weather);
        base = float4(base.rgb + stage_light.diffuse_factor, base.a);
// @djk-endif
    }
    if ((ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u)) {
        base = float4(max(base.rgb, albedo * lighting_settings.map_minlight.rgb), base.a);
    }
    if ((source_map_unbaked_receiver && !ENABLE_MAP_LIGHT_SIMULATION)) {
        base = float4(max(base.rgb, albedo), base.a);
    }
    if ((ENABLE_WEATHER_SURFACE && (wetness > 0.001 || puddle > 0.001))) {
        base = float4(base.rgb + weather_surface_coat(input, weather) + weather_sun_glint(input, weather), base.a);
    }
    if ((ENABLE_PBR && (material_flags() & MATERIAL_FLAG_EMISSIVE_MAP) != 0u)) {
        base = float4(base.rgb + textureSample(emissive_texture, base_sampler, surface_uv).rgb, base.a);
    }
    if ((authored_portal_sampled)) {
        let portal_range = max(material.vector_s.w, 0.001);
        let generated_alpha = clamp(distance(input.world_position,
            camera.camera_pos_time.xyz) / portal_range, 0.0, 1.0);
        let portal_alpha = clamp(base.a * generated_alpha, 0.0, 1.0);
        if (((material_flags_w() & MATERIAL_FLAG_PLANAR_SRC_ALPHA) != 0u)) {
            base = float4(base.rgb + authored_portal_sample.rgb * portal_alpha, 0.0);
        } else {
            base = float4(base.rgb + authored_portal_sample.rgb * (1.0 - portal_alpha), 1.0);
        }
    }
    if ((!ENABLE_SURFACE_DEFORMATION)) {
        return base;
    }
    return shade_surface_deformation(
        input.world_position,
        input.world_normal,
        material_flags_w(),
        material_tc_gen(),
        input.shell_kind,
        input.shell_coverage,
        base
    );
}
// @djk-if ocean


// The reserved ocean pipeline (ocean_pipeline_key) has its own entries, so the
// world vs_main/fs_main carry no ocean code. ocean_shade_surface keeps
// shade_surface's shared prelude (snow normal, mirror clip) before the
// GodotOcean clipmap material.
float4 ocean_shade_surface(VertexOut vertex, bool front) {
    var input = vertex;
    let classic_flags = djk_select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let classic_lightmap_only = (classic_flags & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let ninja_snow = ENABLE_SURFACE_DEFORMATION && !classic_lightmap_only &&
        ninja_snow_receiver_active(input.shell_kind, material_flags_w(), material_tc_gen(), material_flags());
    if ((ninja_snow)) {
        let snow = ninja_snow_material(input.world_position, input.world_normal, camera.camera_pos_time.xyz, camera.camera_forward.xyz);
        input.world_normal = snow.normal;
    }
    if ((ENABLE_PLANAR_REFLECTIONS && dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.5
        && dot(camera.clip_plane.xyz, input.world_position) + camera.clip_plane.w < 0.0)) {
        discard;
    }
    if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        return float4(float3(0.035) + runtime_dynamic_light_debug(input), 1.0);
    }
    let units_per_meter = max(ocean.ocean_info.z, 0.001);
    let coastal=sample_coastal(float3(input.ocean_uv_m.x*units_per_meter,
        ocean.spray_planes[0].x,input.ocean_uv_m.y*units_per_meter));
    if ((coastal.field.w>0.999 && coastal.field.y<0.02)) {discard;}
    if ((!ocean_mask_contains(int(round(input.ocean_vertex)) - 2, input.ocean_uv_m * units_per_meter))) {
        discard;
    }
    let ocean_color = ocean_surface_sample(input, !front);
    if ((ENABLE_LEGACY_FOG && ocean.appearance_b.w < 0.5)) {
        return apply_ocean_legacy_fog(ocean_color, input.world_position);
    }
    return ocean_color;
}


// Only the OceanSurface PSO and its wireframe overlay (`ocean_surface_variant`,
// Enhanced layout whatever the world family) use these entries, and they draw
// only clipmap vertices.
[shader("vertex")]
VertexOut vs_ocean(VertexIn input, uint instance_index : SV_InstanceID, uint vertex_index : SV_VertexID) {
    var output = ocean_world_vertex(input, instance_index, 0xffffffffu);
    if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5)) {
        output.sky_dir_ao = float4(material_gi_vertex_coord(vertex_index, instance_index), output.sky_dir_ao.w);
    }
    return output;
}


[shader("vertex")]
VertexOut vs_ocean_legacy(VertexIn input, [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6, uint instance_index : SV_InstanceID, uint vertex_index : SV_VertexID) {
    var output = ocean_world_vertex(input, instance_index, legacy_dlight_surface_id);
    if ((ENABLE_VOXEL_GI && voxel_gi.origin_enabled.w > 4.5)) {
        output.sky_dir_ao = float4(material_gi_vertex_coord(vertex_index, instance_index), output.sky_dir_ao.w);
    }
    return output;
}


// Never paired with Legacy fog entries: ocean_shade_surface fogs the water itself.
[shader("fragment")]
float4 fs_ocean(VertexOut input, bool front : SV_IsFrontFace) : SV_Target0 {
    if (((camera.render_flags.y & (3u << 24u)) != 0u)) {
        return competitive_one_stage(input.uv);
    }
    if (((camera.render_flags.y & (1u << 23u)) != 0u)) {
        return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    }
    if ((ENABLE_SURFACE_DEFORMATION && surface_deformation_should_discard(
        input.world_position, material_flags_w(), input.world_normal, input.shell_kind, input.shell_coverage, input.clip_position.xy,
        (!ENABLE_PLANAR_REFLECTIONS || camera.render_flags.x == 0u)
    ))) {
        discard;
    }
    if ((input.ocean_vertex >= 1.0 && ocean.appearance_b.w >= 8.0)) {
        return hybrid_rendered_mesh_debug(input);
    }
    let shaded = ocean_shade_surface(input, front);
// @djk-if public_gi_debug
    if (ENABLE_CACHED_WORLD_GI && cached_world_debug_mode() != 0u && camera.render_flags.x == 0u) { return shaded; }
// @djk-endif
    if (((ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled()))) {
        return shaded;
    }
    return legacy_rgb_output(apply_jump_shade(shaded, input.world_position));
}
// @djk-endif
