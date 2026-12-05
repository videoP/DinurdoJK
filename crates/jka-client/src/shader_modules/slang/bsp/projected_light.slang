// Projected legacy dlight redraw; choose the original varying ABI at compile time.
#include "material_color_fog.slang"
#ifdef DJK_LEAN_FOG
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
    [[vk::location(8)]] float4 pbr_lightgrid_direction : TEXCOORD8;
    [[vk::location(9)]] float4 pbr_lightgrid_lighting : TEXCOORD9;
    [[vk::location(10)]] float3 vertex_dlight : TEXCOORD10;
    [[vk::location(11)]] nointerpolation uint legacy_dlight_bits : TEXCOORD11;
    [[vk::location(15)]] nointerpolation float4 baked_sun_fit : TEXCOORD15;
};
#else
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
#endif
struct PointLight {
    float4 position_radius;
    float4 color_intensity;
    float4 emitter;
    float4 shape;
    float4 shadow;
};

[[vk::binding(0,2)]] StructuredBuffer<PointLight> dynamic_lights : register(t0, space2);
#ifdef DJK_LEAN_FOG
float local_light_attenuation(PointLight light, float distance_to_light) {

    let radius = max(light.position_radius.w, 1.0);
    if (light.shadow.y < 0.0) {

        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    return edge * edge;
}
#else
float local_light_attenuation(PointLight light, float distance_to_light) {

    let radius = max(light.position_radius.w, 1.0);
    if (light.shadow.y < 0.0) {

        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    if (light.shadow.w >= 0.5 && !ENABLE_CLUSTERED_LITE_DLIGHTS) {

        let x = distance_to_light / radius;
        if (lighting_settings.map_minlight.w > 0.5) {

            let x2 = x * x;
            let window = clamp(1.0 - x2 * x2, 0.0, 1.0);
            return window * window * (0.25 / (0.25 + x2)) * 2.04;
        }
        return max(1.0 - x * x, 0.0);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    return edge * edge;
}
#endif
float emitter_visibility(PointLight light, float3 direction_to_light) {

    if (light.shadow.w >= 0.5 && light.emitter.w > 2.5) {
        let cone_cos = dot(normalize(light.emitter.xyz), -direction_to_light);
        let inner = clamp(light.shape.x, -1.0, 1.0);
        let outer = clamp(light.shape.y, -1.0, inner);
        if (inner - outer <= 1.0e-5) {
            return wgsl_select(0.0, 1.0, cone_cos >= inner);
        }
        return smoothstep(outer, inner, cone_cos);
    }
    if (light.emitter.w < 0.5) {
        return 1.0;
    }
    let facing = dot(normalize(light.emitter.xyz), -direction_to_light);
    if (light.emitter.w > 1.5) {
        return abs(facing);
    }
    return max(facing, 0.0);
}

// lighting/dynamic.wgsl::local_light_surface_scale
float local_light_surface_scale(PointLight light) {
    if (light.shadow.y < 0.0) {
        return 0.318309886;
    }
    if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
        return 1.0;
    }
    if (ENABLE_CLUSTERED_LITE_DLIGHTS && light.shadow.w >= 0.5) {
        return 2.20;
    }
    return 0.35;
}

// lighting/dynamic.wgsl::dynamic_light_debug_enabled
bool dynamic_light_debug_enabled() {

    return (lighting_settings.feature_flags.z & 0x100u) != 0u;
}

// lighting/dynamic.wgsl::openjk_dlight_fallback_texel
float openjk_dlight_fallback_texel(int2 coord) {
    let x = float(clamp(coord.x, 0, 15));
    let y = float(clamp(coord.y, 0, 15));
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

// lighting/dynamic.wgsl::sample_openjk_dlight_fallback
float sample_openjk_dlight_fallback(float2 uv) {
    let clamped_uv = clamp(uv, float2(0.0), float2(1.0));

    let texel = clamped_uv * 16.0 - float2(0.5);
    let base = int2(int(floor(texel.x)), int(floor(texel.y)));
    let frac_part = frac(texel);
    let a = openjk_dlight_fallback_texel(base);
    let b = openjk_dlight_fallback_texel(base + int2(1, 0));
    let c = openjk_dlight_fallback_texel(base + int2(0, 1));
    let d = openjk_dlight_fallback_texel(base + int2(1, 1));
    return lerp(lerp(a, b, frac_part.x), lerp(c, d, frac_part.x), frac_part.y);
}

// lighting/dynamic.wgsl::openjk_projected_dlight_contribution
float3 openjk_projected_dlight_contribution(VertexOut input) {
    if (!ENABLE_LEGACY_DLIGHTS || camera.render_flags.x != 0u || lighting_settings.values.y == 0u) {
        return float3(0.0);
    }

    let transient_start = min(lighting_settings.local_shadows.w, lighting_settings.values.y);
    let transient_count = min(lighting_settings.values.y - transient_start, 32u);
    let dlight_bits = input.legacy_dlight_bits;
    if (transient_count == 0u || dlight_bits == 0u) {
        return float3(0.0);
    }

    let dp_x = ddx(input.world_position);
    let dp_y = ddy(input.world_position);
    let plane_cross = cross(dp_x, dp_y);
    let plane_len_sq = dot(plane_cross, plane_cross);
    if (plane_len_sq < 1.0e-10) {
        return float3(0.0);
    }
    var plane_normal = plane_cross * rsqrt(plane_len_sq);
    if (dot(plane_normal, input.world_normal) < 0.0) {
        plane_normal = -plane_normal;
    }

    let diffuse = base_texel_linear(base_texture.Sample(base_sampler, input.uv)).rgb;
    var contribution = float3(0.0);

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

        let projected_texel_radius = 0.5 * planar_distance / projected_radius;
        let dlight_image = sample_openjk_dlight_fallback(
            float2(0.5 + projected_texel_radius, 0.5)
        );
        if (dlight_image <= 0.0) {
            continue;
        }

        let plane_modulate = 1.0 - (plane_distance * plane_distance) / radius_sq;
        let distance_to_light = length(to_light);
        if (distance_to_light <= 1.0e-5) { continue; }
        let emission_visibility = emitter_visibility(light, to_light / distance_to_light);
        if (emission_visibility <= 0.0) { continue; }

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

[shader("fragment")]
float4 fs_legacy_dlight_pass(VertexOut input) : SV_Target0 {
    if (input.legacy_dlight_bits == 0u || (material_flags() & MATERIAL_FLAG_DYNAMIC_RECEIVER) == 0u || camera.render_flags.x != 0u) {
        discard;
    }

    var contribution = openjk_projected_dlight_contribution(input);
    if (dot(contribution, contribution) <= 1.0e-12) {
        discard;
    }

    if (ENABLE_LEGACY_FOG && !(ENABLE_DYNAMIC_LIGHT_DEBUG && dynamic_light_debug_enabled())) {
        contribution *= 1.0 - legacy_separate_fog(input.world_position).a;
    }
    return float4(contribution, 0.0);
}
