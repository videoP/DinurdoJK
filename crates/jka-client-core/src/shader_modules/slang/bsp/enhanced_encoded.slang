// Enhanced encoded ordinary raster source slice. Eligibility in port.json is mandatory.
#include "material_color_fog.slang"
struct VertexOut {
    float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 lightmap_uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float4 sky_dir_ao : TEXCOORD3;
    [[vk::location(4)]] float3 world_position : TEXCOORD4;
    [[vk::location(5)]] float3 world_normal : TEXCOORD5;
    [[vk::location(6)]] nointerpolation uint shell_kind : TEXCOORD6;
    [[vk::location(7)]] float shell_coverage : TEXCOORD7;
    [[vk::location(8)]] float ocean_wave_height : TEXCOORD8;
    [[vk::location(9)]] float2 ocean_uv_m : TEXCOORD9;
    [[vk::location(10)]] nointerpolation float ocean_vertex : TEXCOORD10;
    [[vk::location(11)]] float4 pbr_lightgrid_direction : TEXCOORD11;
    [[vk::location(12)]] float4 pbr_lightgrid_lighting : TEXCOORD12;
    [[vk::location(13)]] float3 vertex_dlight : TEXCOORD13;
    [[vk::location(14)]] nointerpolation uint legacy_dlight_bits : TEXCOORD14;
    [[vk::location(15)]] nointerpolation float4 baked_sun_fit : TEXCOORD15;
};

// lighting/reflections.wgsl#material_matches_planar_plane
bool material_matches_planar_plane(float4 selected_plane) {
    let material_len2 = dot(material.planar_plane.xyz, material.planar_plane.xyz);
    if (material_len2 <= 0.5) {
        return false;
    }
    let material_n = normalize(material.planar_plane.xyz);
    let selected_n = normalize(selected_plane.xyz);
    let alignment = dot(material_n, selected_n);
    let plane_delta = wgsl_select(
        abs(material.planar_plane.w + selected_plane.w),
        abs(material.planar_plane.w - selected_plane.w),
        alignment >= 0.0
    );
    return abs(alignment) > 0.999 && plane_delta < 2.0;
}

// lighting/reflections.wgsl#planar_slot_for_surface
int planar_slot_for_surface(VertexOut input, bool promoted_environment) {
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
            let distance_to_plane = abs(dot(selected_n, input.world_position) + selected_plane.w);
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
    return planar_reflection_texture.Load(int4(clamp(pixel, int2(0), maximum), slot, 0));
}

float4 sample_planar_reflection(float2 fragment_position, int slot, bool soften_environment) {
    let dimensions_u = planar_dimensions();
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
        planar_reflection_texture.SampleLevel(planar_reflection_sampler, float3(uv, float(slot)), 0.0) * 0.36
        + planar_reflection_texture.SampleLevel(planar_reflection_sampler, float3(uv + float2(radius.x, 0.0), float(slot)), 0.0) * 0.16
        + planar_reflection_texture.SampleLevel(planar_reflection_sampler, float3(uv - float2(radius.x, 0.0), float(slot)), 0.0) * 0.16
        + planar_reflection_texture.SampleLevel(planar_reflection_sampler, float3(uv + float2(0.0, radius.y), float(slot)), 0.0) * 0.16
        + planar_reflection_texture.SampleLevel(planar_reflection_sampler, float3(uv - float2(0.0, radius.y), float(slot)), 0.0) * 0.16;
    return float4(softened.rgb * 0.90, softened.a);
}

// materials/pbr_surface.wgsl::geometric_frame
struct TangentFrame { float3 tangent; float3 bitangent; float3 normal; };
TangentFrame make_frame(float3 t,float3 b,float3 n) { TangentFrame f; f.tangent=t; f.bitangent=b; f.normal=n; return f; }

TangentFrame geometric_frame(VertexOut input) {
    let geometric = normalize(input.world_normal);
    var helper = float3(0.0, 0.0, 1.0);
    if (abs(geometric.z) > 0.9) {
        helper = float3(0.0, 1.0, 0.0);
    }
    let tangent = normalize(cross(helper, geometric));
    let bitangent = normalize(cross(geometric, tangent));
    return make_frame(tangent, bitangent, geometric);
}

// materials/pbr_surface.wgsl::cotangent_frame
TangentFrame cotangent_frame(VertexOut input) {
    let geometric = normalize(input.world_normal);
    let dp1 = ddx(input.world_position);
    let dp2 = ddy(input.world_position);
    let duv1 = ddx(input.uv);
    let duv2 = ddy(input.uv);
    let determinant = duv1.x * duv2.y - duv1.y * duv2.x;
    if (abs(determinant) <= 1e-4 * length(duv1) * length(duv2)) {
        return geometric_frame(input);
    }
    let tangent = normalize((dp1 * duv2.y - dp2 * duv1.y) / determinant);
    let bitangent = normalize((-dp1 * duv2.x + dp2 * duv1.x) / determinant);
    return make_frame(tangent, bitangent, geometric);
}

// materials/pbr_surface.wgsl::companion_sample_height
float4 companion_sample_height(float2 uv, float2 uv_dx, float2 uv_dy) {
    if (PBR_COMPANION_SAMPLER) {
        if (POM_MIP_AWARE) {
            return height_texture.SampleGrad(pbr_sampler, uv, uv_dx, uv_dy);
        }
        return height_texture.SampleLevel(pbr_sampler, uv, 0.0);
    }
    if (POM_MIP_AWARE) {
        return height_texture.SampleGrad(base_sampler, uv, uv_dx, uv_dy);
    }
    return height_texture.SampleLevel(base_sampler, uv, 0.0);
}

// materials/pbr_surface.wgsl::parallax_uv
float2 parallax_uv(VertexOut input, TangentFrame shared_frame) {
    if (!ENABLE_POM || (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) == 0u) {
        return input.uv;
    }
    var frame = shared_frame;
    if (!PBR_SHARED_TANGENT_FRAME) {
        frame = cotangent_frame(input);
    }
    let view_world = normalize(camera.camera_pos_time.xyz - input.world_position);
    let view_ts = float3(
        dot(view_world, frame.tangent),
        dot(view_world, frame.bitangent),
        dot(view_world, frame.normal)
    );
    if (view_ts.z <= 0.05) {
        return input.uv;
    }

    let renderer_height_scale = max(float(pbr_settings.values.z) * 0.001, 0.001);
    let height_scale = wgsl_select(renderer_height_scale, material.params.y, material.params.y > 0.0);
    let grazing = 1.0 - clamp(view_ts.z, 0.0, 1.0);
    var layer_count = uint(round(lerp(8.0, 24.0, grazing)));
    let uv_dx = ddx(input.uv);
    let uv_dy = ddy(input.uv);
    if (POM_ADAPTIVE_STEPS) {

        let uv_per_pixel = max(max(length(uv_dx), length(uv_dy)), 1e-6);
        let max_uv_shift = length((view_ts.xy / max(view_ts.z, 0.1)) * height_scale);
        let displacement_pixels = max_uv_shift / uv_per_pixel;
        if (displacement_pixels < 0.35) {
            return input.uv;
        }
        let screen_layers = clamp(ceil(displacement_pixels * 2.0), 4.0, 24.0);
        layer_count = max(4u, min(layer_count, uint(screen_layers)));
    }
    let safe_layer_count = max(layer_count, 1u);
    let layer_depth = 1.0 / float(safe_layer_count);
    let uv_step = (view_ts.xy / max(view_ts.z, 0.1)) * height_scale / float(safe_layer_count);

    var uv = input.uv;
    var previous_uv = uv;
    var current_layer_depth = 0.0;
    let first_height_sample = companion_sample_height(uv, uv_dx, uv_dy);
    var sampled_depth = 1.0 - wgsl_select(first_height_sample.r, first_height_sample.a, (material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u);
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
        sampled_depth = 1.0 - wgsl_select(height_sample.r, height_sample.a, (material_flags() & MATERIAL_FLAG_HEIGHT_FROM_ALPHA) != 0u);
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

float4 shade_surface(VertexOut VertexOut_unused, bool front) {
    var input = VertexOut_unused;
    let classic_flags = wgsl_select(0u, camera.render_flags.z, ENABLE_CLASSIC_RENDER_FLAGS);
    let classic_fullbright = (classic_flags & CLASSIC_FULLBRIGHT) != 0u;
    let classic_vertex_light = (classic_flags & CLASSIC_VERTEX_LIGHT) != 0u;
    let classic_lightmap_only = (classic_flags & CLASSIC_LIGHTMAP_ONLY) != 0u;
    let explicit_lightmap_stage = (material_flags() & MATERIAL_FLAG_EXPLICIT_LIGHTMAP) != 0u;
    let has_lightmap = (material_flags() & MATERIAL_FLAG_HAS_LIGHTMAP) != 0u;
    let opaque_stage = (material_flags() & MATERIAL_FLAG_OPAQUE_STAGE) != 0u;
    let vertex_baked_pbr = opaque_stage && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && (material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u;
    if (ENABLE_PLANAR_REFLECTIONS && dot(camera.clip_plane.xyz, camera.clip_plane.xyz) > 0.5
        && dot(camera.clip_plane.xyz, input.world_position) + camera.clip_plane.w < 0.0) {
        discard;
    }
    let encoded_tint = uses_legacy_constant_tint(material.header.w);
    var stage_color = float4(wgsl_select(material.color.rgb, float3(1.0), encoded_tint), material.color.a);
    if ((material_flags() & MATERIAL_FLAG_RGB_VERTEX) != 0u) {
        stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a);
    } else if ((material_flags() & MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX) != 0u) {
        stage_color = float4(
            stage_color.rgb * (float3(1.0) - input.color.rgb),
            stage_color.a);
    }
    if ((material_flags() & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        stage_color.a = stage_color.a * input.color.a;
    } else if ((material_flags() & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        stage_color.a = stage_color.a * (1.0 - input.color.a);
    }
    stage_color = apply_wave_gens(stage_color);
    if ((material_flags_w() & MATERIAL_FLAG_BAKED_ADDITIVE) != 0u) { stage_color = float4(stage_color.rgb * input.color.rgb, stage_color.a); }
    let authored_planar = ENABLE_PLANAR_REFLECTIONS && (material_flags() & MATERIAL_FLAG_PLANAR_REFLECTION) != 0u;
    let tcgen_environment = material_tc_gen() == 3u;
    let environment_mode = ENABLE_PLANAR_REFLECTIONS && planar_reflection.viewport.w > 0.5;

    let authored_environment_effect = (material_flags_w() & MATERIAL_FLAG_AUTHORED_ENVIRONMENT) != 0u;
    let promoted_environment = tcgen_environment && environment_mode && !authored_environment_effect;
    let planar_candidate = authored_planar || promoted_environment;
    let planar_debug_surface = (material_flags() & MATERIAL_FLAG_PLANAR_DEBUG) != 0u || promoted_environment;
    var planar_debug_mode = 0u;
    if (ENABLE_PLANAR_DEBUG) {
        planar_debug_mode = uint(planar_reflection.debug.x + 0.5);
    }
    var planar_slot = -1;
    if (ENABLE_PLANAR_REFLECTIONS) {
        planar_slot = planar_slot_for_surface(input, promoted_environment);
    }
    let selected_plane = planar_slot >= 0;

    if (planar_debug_mode == 1u && planar_debug_surface) {
        let candidate_color = wgsl_select(
            float3(1.0, 0.45, 0.05),
            float3(0.05, 0.85, 1.0),
            authored_planar
        );
        return float4(candidate_color, 1.0);
    }

    if (planar_debug_mode == 2u && planar_debug_surface) {
        let selection_color = wgsl_select(
            float3(0.95, 0.05, 0.08),
            float3(0.05, 1.0, 0.18),
            selected_plane
        );
        return float4(selection_color, 1.0);
    }

    let wake_slope = vanilla_wake_slope(input.world_position, material_flags_w(), material_flags(), material_tc_gen());
    input.world_normal = vanilla_wake_normal(input.world_normal, wake_slope);
    var shared_frame = make_frame(float3(1,0,0),float3(0,1,0),float3(0,0,1));
    if (PBR_SHARED_TANGENT_FRAME && ENABLE_POM && (material_flags() & MATERIAL_FLAG_HEIGHT_MAP) != 0u) { shared_frame = cotangent_frame(input); }
    let surface_uv = vanilla_wake_uv(parallax_uv(input, shared_frame), wake_slope);
    var source_sample = base_texture.Sample(base_sampler, surface_uv);
    if (ENABLE_DETAIL_TEXTURES && (material_flags_w() & MATERIAL_FLAG_DETAIL) != 0u) {

        var detail_weight = 1.0;
        if (pbr_settings.deluxe.z > 0.5) {
            let fade_distance = max(pbr_settings.deluxe.w, 1.0);
            let to_surface = input.world_position - camera.camera_pos_time.xyz;

            let distance_ratio_sq = dot(to_surface, to_surface) / (fade_distance * fade_distance);
            let far_weight = clamp(distance_ratio_sq * distance_ratio_sq, 0.0, 1.0);
            detail_weight = 1.0 - far_weight;
        }

        if (detail_weight > 0.0) {
            let detail_linear = detail_texture.Sample(detail_sampler, surface_uv * 8.0).rgb;

            let lo = detail_linear * 12.92;
            let hi = 1.055 * pow(max(detail_linear, float3(0.0)), float3(1.0 / 2.4)) - 0.055;
            let detail_encoded = wgsl_select(lo, hi, detail_linear > float3(0.0031308));
            let detail_factor = detail_encoded * 2.0;

            let faded_detail_factor = lerp(float3(1.0), detail_factor, detail_weight);
            source_sample = float4(source_sample.rgb * faded_detail_factor, source_sample.a);
        }
    }

    var authored_portal_sample = float4(0.0);
    var authored_portal_sampled = false;
    if (planar_candidate && selected_plane) {
        let debug_raw = planar_debug_mode == 4u || planar_debug_mode == 5u;
        let reflected = sample_planar_reflection(
            input.clip_position.xy,
            planar_slot,
            promoted_environment && !debug_raw
        );
        if (debug_raw) {
            return float4(reflected.rgb, 1.0);
        }
        if (promoted_environment) {

            let blended_environment = (material_flags() & MATERIAL_FLAG_BLENDED_ENVIRONMENT) != 0u;
            let response = wgsl_select(
                float3(1.0),
                source_sample.rgb,
                blended_environment
            );
            source_sample = float4(reflected.rgb * response, source_sample.a);
        } else if (authored_planar && (material_flags_w() & (MATERIAL_FLAG_PLANAR_SRC_ALPHA | MATERIAL_FLAG_PLANAR_ONE_MINUS_SRC_ALPHA)) != 0u) {

            authored_portal_sample = reflected;
            authored_portal_sampled = true;
        } else {
            source_sample = reflected;
        }
    } else if ((planar_debug_mode == 4u || planar_debug_mode == 5u) && planar_debug_surface) {
        return float4(0.95, 0.05, 0.75, 1.0);
    }

    let explicit_lightmap_flux = source_sample.a;
    if (explicit_lightmap_stage) { source_sample.a = 1.0; }

    if (explicit_lightmap_stage) {
        if (classic_fullbright || (classic_vertex_light && classic_lightmap_only)) {
            source_sample = float4(1.0);
        } else if (classic_vertex_light) {
            source_sample = float4(input.color.rgb, source_sample.a);
        }
    }

    if (classic_lightmap_only && has_lightmap
        && !explicit_lightmap_stage
        && (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) == 0u) {
        if (opaque_stage) {
            source_sample = float4(1.0);
            stage_color = float4(1.0);
        } else {
            discard;
        }
    }

    var base: float4;
    if (encoded_modulation_stage()) { base = legacy_encoded_modulate(source_sample, stage_color); }
    else { base = legacy_constant_sample(base_texel_linear(source_sample), material.color.rgb, encoded_tint) * stage_color; }
    let mask_alpha = wgsl_select(base.a, source_sample.a * material.color.a,
        (material_flags() & MATERIAL_FLAG_MASK_TEXTURE_ALPHA) != 0u);
    if (ENABLE_ALPHA_TEST && material_alpha_rejects(mask_alpha)) { discard; }
    let albedo_texel = base_texel_linear(source_sample).rgb;
    let albedo = wgsl_select(base.rgb, albedo_texel * material.color.rgb, vertex_baked_pbr);
    let source_map_unbaked_receiver = ENABLE_SOURCE_MAP_WORLD
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u;
    if (ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u) {

        base = float4(albedo * lighting_settings.map_ambient.rgb, base.a);
    }
    if ((material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u && input.lightmap_uv.x >= 0.0) {
        let lightmap_sample = lightmap_texture.Sample(lightmap_sampler, input.lightmap_uv);
        var lightmap_color = lightmap_sample.rgb;
        if (classic_fullbright) {

            lightmap_color = float3(1.0);
        } else if (classic_vertex_light) {

            lightmap_color = wgsl_select(input.color.rgb, float3(1.0), classic_lightmap_only);
        }
        if (classic_lightmap_only) {

            base = float4(lightmap_color, base.a);
        } else {
            base = float4(implicit_lightmap_rgb(base.rgb, lightmap_color), base.a);
        }
    }
    if ((material_flags() & MATERIAL_FLAG_EXTRA_STATIC_LIGHTSTYLE) != 0u) { return base; }
    if (classic_lightmap_only && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u && !has_lightmap) {
        base = float4(wgsl_select(input.color.rgb, float3(1.0), classic_vertex_light), base.a);
    }

    if (ENABLE_STATIC_BSP_AO && (camera.render_flags.y & 1u) != 0u && classic_flags == 0u
        && (material_tc_gen() == 1u || (material_flags() & MATERIAL_FLAG_IMPLICIT_LIGHTMAP) != 0u || (material_flags() & MATERIAL_FLAG_VERTEX_LIT) != 0u)) {
        let static_ao = clamp(input.sky_dir_ao.w, 0.0, 1.0);
        base = float4(base.rgb * static_ao, base.a);
    }
    if ((material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u && ENABLE_VERTEX_DLIGHTS) {
        base = float4(base.rgb + albedo * input.vertex_dlight, base.a);
    }
    if (ENABLE_MAP_LIGHT_SIMULATION
        && (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) != 0u
        && input.lightmap_uv.x < 0.0
        && (material_flags() & MATERIAL_FLAG_VERTEX_LIT) == 0u) {

        base = float4(max(base.rgb, albedo * lighting_settings.map_minlight.rgb), base.a);
    }
    if (source_map_unbaked_receiver && !ENABLE_MAP_LIGHT_SIMULATION) {

        base = float4(max(base.rgb, albedo), base.a);
    }
    if (ENABLE_PBR && (material_flags() & MATERIAL_FLAG_EMISSIVE_MAP) != 0u) {

        base = float4(base.rgb + emissive_texture.Sample(base_sampler, surface_uv).rgb, base.a);
    }
    if (authored_portal_sampled) {

        let portal_range = max(material.vector_s.w, 0.001);
        let generated_alpha = clamp(distance(input.world_position,
            camera.camera_pos_time.xyz) / portal_range, 0.0, 1.0);
        let portal_alpha = clamp(base.a * generated_alpha, 0.0, 1.0);
        if ((material_flags_w() & MATERIAL_FLAG_PLANAR_SRC_ALPHA) != 0u) {

            base = float4(base.rgb + authored_portal_sample.rgb * portal_alpha, 0.0);
        } else {

            base = float4(base.rgb + authored_portal_sample.rgb * (1.0 - portal_alpha), 1.0);
        }
    }
    return base;
}

[shader("fragment")]
float4 fs_main(VertexOut input, bool front : SV_IsFrontFace) : SV_Target0 {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) return competitive_one_stage(input.uv);
    if ((camera.render_flags.y & (1u << 23u)) != 0u) return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    let shaded = shade_surface(input, front);
    return legacy_rgb_output(apply_jump_shade(shaded, input.world_position));
}

[shader("fragment")]
float4 fs_main_legacy_fog(VertexOut input, bool front : SV_IsFrontFace) : SV_Target0 {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) return competitive_one_stage(input.uv);
    if ((camera.render_flags.y & (1u << 23u)) != 0u) return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    let shaded = shade_surface(input, front);
    return legacy_rgb_output(apply_legacy_fog(apply_jump_shade(shaded, input.world_position), input.world_position));
}

[shader("fragment")]
float4 fs_legacy_fog_pass(VertexOut input) : SV_Target0 {
    let fog = legacy_separate_fog(input.world_position);
    if (legacy_fog.values.w >= 1.5) return encoded_world_output(legacy_fog_dither_alpha(fog, input.clip_position.xy));
    return encoded_world_output(fog);
}

[[vk::binding(5,1)]] Texture2D<float4> sky_rt : register(t5,space1);
[[vk::binding(11,1)]] SamplerState sky_sampler : register(s11,space1);
float4 classic_three_stage_rgb(VertexOut input, float4 shaded_base) {
    let wake_uv = vanilla_wake_uv(input.uv, vanilla_wake_slope(input.world_position, material.header.w, material.header.z, material.header.x));

    let diffuse = base_texture.Sample(base_sampler, wake_uv).rgb;
    let lightmap = lightmap_texture.Sample(lightmap_sampler, input.lightmap_uv).rgb;
    let overlay_sample = sky_rt.Sample(sky_sampler, wake_uv);

    let vertex_alpha = clamp(input.color.a * overlay_sample.a, 0.0, 1.0);
    let encoded = lerp(
        legacy_rgb_encode(diffuse) * legacy_rgb_encode(lightmap),
        legacy_rgb_encode(overlay_sample.rgb), vertex_alpha);

    let original_base = diffuse * lightmap;
    let extra_lighting = (shaded_base.rgb - original_base) * (1.0 - vertex_alpha);
    return float4(max(legacy_rgb_decode(encoded) + extra_lighting,
        float3(0.0)), 1.0);
}

[shader("fragment")]
float4 fs_legacy_srgb_three_stage(VertexOut input, bool front : SV_IsFrontFace) : SV_Target0 {
    if ((camera.render_flags.y & (3u << 24u)) != 0u) return competitive_one_stage(input.uv);
    if ((camera.render_flags.y & (1u << 23u)) != 0u) return competitive_one_stage_lit(input.uv, input.lightmap_uv, input.color);
    let shaded_base = shade_surface(input, front);
    let result = apply_jump_shade(classic_three_stage_rgb(input, shaded_base), input.world_position);
    if (ENABLE_LEGACY_FOG) return encoded_world_output(apply_legacy_fog(result, input.world_position));
    return encoded_world_output(result);
}
