// Translation of the composed ssr_temporal WGSL. Matrices are WGSL column arrays.
#include "post_translation_ops.slang"
struct SsrTemporalSettings {
    float4 viewport_history;
    float4 camera_pos_time;
    float4 previous_camera_pos;
    float4 view_proj[4];
    float4 inv_view_proj[4];
    float4 prev_view_proj[4];
};

[[vk::binding(0, 0)]] Texture2D<float4> scene_texture : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState scene_sampler : register(s1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> linear_depth_texture : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float4> history_radiance_texture : register(t3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> history_depth_texture : register(t4, space0);
[[vk::binding(5, 0)]] ConstantBuffer<SsrTemporalSettings> settings : register(b5, space0);
[[vk::binding(6, 0)]] Texture2D<float4> weather_occlusion_height : register(t6, space0);
[[vk::binding(7, 0)]] SamplerState weather_occlusion_sampler : register(s7, space0);
[[vk::binding(8, 0)]] ConstantBuffer<WeatherSurfaceSettings> weather_surface : register(b8, space0);
[[vk::binding(9, 0)]] Texture2D<float4> reflection_policy_texture : register(t9, space0);
[[vk::binding(10, 0)]] Texture2D<float4> ssr_visibility_texture : register(t10, space0);

float4 transform(float4 columns[4], float4 v) {
    return columns[0] * v.x + columns[1] * v.y + columns[2] * v.z + columns[3] * v.w;
}
struct VertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};
struct SsrSample {
    float3 radiance;
    float weight;
};

struct SsrFragmentOut {
    float4 radiance : SV_Target0;
    float depth : SV_Target1;
};

[shader("vertex")]
VertexOut vs_main(uint vertex_index : SV_VulkanVertexID) {
    var positions : float2[3] = {float2(-1.0, -3.0),
        float2(-1.0, 1.0),
        float2(3.0, 1.0)};
    let p = positions[vertex_index];
    var djk_out : VertexOut = {};
    djk_out.position = float4(p, 0.0, 1.0);
    djk_out.uv = float2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return djk_out;
}
bool valid_depth(float depth) {
    return depth > 0.0 && depth < 999999.0;
}
float3 scene(float2 uv) {
    return scene_texture.Sample(scene_sampler, clamp(uv, float2(0.0), float2(1.0))).rgb;
}
float depth_at_pixel(int2 pixel) {
    let dims = djk_dimensions(linear_depth_texture);
    let max_pixel = int2(int(dims.x) - 1, int(dims.y) - 1);
    return djk_load(linear_depth_texture, clamp(pixel, int2(0), max_pixel), 0).x;
}

float depth_at_uv(float2 uv) {
    let dims = djk_dimensions(linear_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let pixel = int2(
        int(clamp(uv.x, 0.0, 0.999999) * dims_f.x),
        int(clamp(uv.y, 0.0, 0.999999) * dims_f.y)
    );
    return depth_at_pixel(pixel);
}
float4 reflection_policy_at_uv(float2 uv) {
    let dims = djk_dimensions(reflection_policy_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let max_pixel = int2(int(dims.x) - 1, int(dims.y) - 1);
    let pixel = int2(
        int(clamp(uv.x, 0.0, 0.999999) * dims_f.x),
        int(clamp(uv.y, 0.0, 0.999999) * dims_f.y)
    );
    return djk_load(reflection_policy_texture, clamp(pixel, int2(0), max_pixel), 0);
}

bool ssr_frontmost_at_uv(float2 uv) {
    let bsp_depth = depth_at_uv(uv);
    if (!valid_depth(bsp_depth)) {
        return false;
    }

    let dims = djk_dimensions(ssr_visibility_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let max_pixel = int2(int(dims.x) - 1, int(dims.y) - 1);
    let pixel = clamp(
        int2(
            int(clamp(uv.x, 0.0, 0.999999) * dims_f.x),
            int(clamp(uv.y, 0.0, 0.999999) * dims_f.y)
        ),
        int2(0),
        max_pixel
    );
    let device_depth = djk_load(ssr_visibility_texture, pixel, 0).x;
    if (device_depth <= 0.0) {
        return false;
    }

    let pixel_uv = (float2(pixel) + float2(0.5)) / dims_f;
    let ndc = float4(
        pixel_uv.x * 2.0 - 1.0,
        1.0 - pixel_uv.y * 2.0,
        device_depth,
        1.0
    );
    var world = transform(settings.inv_view_proj, ndc);
    if (abs(world.w) <= 1.0e-6) {
        return false;
    }
    world = world / world.w;
    let scene_depth = distance(world.xyz, settings.camera_pos_time.xyz);
    let tolerance = max(2.0, bsp_depth * 0.002);
    return scene_depth + tolerance >= bsp_depth;
}

float history_depth_at_uv(float2 uv) {
    let dims = djk_dimensions(history_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let max_pixel = int2(int(dims.x) - 1, int(dims.y) - 1);
    let pixel = int2(
        int(clamp(uv.x, 0.0, 0.999999) * dims_f.x),
        int(clamp(uv.y, 0.0, 0.999999) * dims_f.y)
    );
    return djk_load(history_depth_texture, clamp(pixel, int2(0), max_pixel), 0).x;
}

float3 world_ray(float2 uv) {
    
    let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var world_far = transform(settings.inv_view_proj, ndc);
    world_far = world_far / max(abs(world_far.w), 1e-6);
    return normalize(world_far.xyz - settings.camera_pos_time.xyz);
}
float3 world_position(float2 uv, float depth) {
    return settings.camera_pos_time.xyz + world_ray(uv) * depth;
}
float3 project_uv(float3 world) {
    let clip = transform(settings.view_proj, float4(world, 1.0));
    if (clip.w <= 1e-5) {
        return float3(-10.0, -10.0, -1.0);
    }
    let ndc = clip.xyz / clip.w;
    return float3(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, ndc.z);
}
float3 previous_uv(float3 world) {
    let clip = transform(settings.prev_view_proj, float4(world, 1.0));
    if (clip.w <= 1e-5) {
        return float3(-1.0, -1.0, -1.0);
    }
    let ndc = clip.xyz / clip.w;
    return float3(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, ndc.z);
}
float3 surface_normal(float2 uv, float centre_depth) {
    let dims = djk_dimensions(linear_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let centre_pixel = int2(
        int(clamp(uv.x, 0.0, 0.999999) * dims_f.x),
        int(clamp(uv.y, 0.0, 0.999999) * dims_f.y)
    );
    let px = centre_pixel + int2(1, 0);
    let py = centre_pixel + int2(0, 1);
    let dx_depth = depth_at_pixel(px);
    let dy_depth = depth_at_pixel(py);
    if (!valid_depth(dx_depth) || !valid_depth(dy_depth)) {
        return normalize(-world_ray(uv));
    }
    let uvx = (float2(px) + float2(0.5)) / dims_f;
    let uvy = (float2(py) + float2(0.5)) / dims_f;

    let uv0 = (float2(centre_pixel) + float2(0.5)) / dims_f;
    let p0 = world_position(uv0, centre_depth);
    let p1 = world_position(uvx, dx_depth);
    let p2 = world_position(uvy, dy_depth);
    var n = normalize(cross(p1 - p0, p2 - p0));
    let toward_camera = normalize(settings.camera_pos_time.xyz - p0);
    if (dot(n, toward_camera) < 0.0) {
        n = -n;
    }
    return n;
}

struct SsrWeather {
    float wetness;
    float puddle;
    float3 water_normal;
};

SsrWeather ssr_weather(float3 world, float3 normal) {
    var result : SsrWeather = {};
    result.wetness = 0.0;
    result.puddle = 0.0;
    result.water_normal = float3(0.0, 1.0, 0.0);
    if ((weather_surface.amount_distance.x <= 0.001 && weather_surface.puddle.x <= 0.001)
        || weather_surface.occlusion_size.z == 0u
        || weather_surface.occlusion_size.x == 0u
        || weather_surface.occlusion_size.y == 0u) {
        return result;
    }

    let to_surface = world - settings.camera_pos_time.xyz;
    let fade_start = weather_surface.film_fade.x;
    let distance_weight = 1.0 - smoothstep(
        fade_start,
        max(weather_surface.film_fade.y, fade_start + 1.0),
        length(to_surface)
    );
    let field = weather_sample_field(
        weather_occlusion_height,
        world,
        weather_surface.occlusion_uv.xy,
        weather_surface.occlusion_uv.zw,
        normalize(normal).y
    );

    let normal_y = normalize(normal).y;
    let orientation = smoothstep(-0.45, 0.12, normal_y);
    var wetness = clamp(weather_surface.amount_distance.x * weather_surface.amount_distance.w
        * distance_weight * field.exposure * orientation, 0.0, 1.0);

    let accumulation = clamp(weather_surface.puddle.x, 0.0, 1.0);
    if (accumulation > 0.001 && field.exposure > 0.001) {
        let shape = weather_puddle_shape(field, world.xz, accumulation, weather_surface.look.x);
        let upright = smoothstep(0.75, 0.95, normal_y);
        let coverage = shape.coverage * field.exposure * upright;
        result.puddle = coverage;
        wetness = max(wetness, max(coverage * 0.96, shape.damp * field.exposure * upright * 0.85));
        if (coverage > 0.001) {

            let detail = weather_surface.look.z
                * (1.0 - smoothstep(1200.0, 2800.0, length(to_surface)));
            let gradient = (weather_water_gradient(
                world.xz,
                weather_surface.puddle.y,
                clamp(weather_surface.puddle.z, 0.0, 1.0),
                weather_surface.wind.xy,
                detail
            ) + weather_wake_gradient(world)) * smoothstep(0.0, 0.5, shape.depth);
            result.water_normal = weather_water_normal(gradient, lerp(0.07, 0.11, detail));
        }
    }
    result.wetness = wetness;
    return result;
}

float3 scene_level(float2 uv) {
    return scene_texture.SampleLevel(scene_sampler, clamp(uv, float2(0.0), float2(1.0)), 0.0).rgb;
}

static const float SSR_STREAK_MAX_SPACING_PX = 2.0;
static const float SSR_STREAK_GOLDEN = 0.6180339887;

float ssr_streak_offset(float index, float jitter) {
    return index + frac(jitter + index * SSR_STREAK_GOLDEN) - 0.5;
}

float3 ssr_streaked_scene(float2 hit_uv, float3 hit_world, float length_px, float jitter) {
    let viewport = max(settings.viewport_history.xy, float2(1.0));
    var axis_px = (project_uv(hit_world + float3(0.0, 96.0, 0.0)).xy - hit_uv) * viewport;
    let axis_length = length(axis_px);
    if (length_px < 1.0 || axis_length < 0.5) {
        return scene_level(hit_uv);
    }
    axis_px = axis_px / axis_length;
    let spacing_px = min(length_px * 0.25, SSR_STREAK_MAX_SPACING_PX);
    let spacing_uv = axis_px * spacing_px / viewport;
    return scene_level(hit_uv + spacing_uv * ssr_streak_offset(-2.0, jitter)) * 0.06
        + scene_level(hit_uv + spacing_uv * ssr_streak_offset(-1.0, jitter)) * 0.24
        + scene_level(hit_uv + spacing_uv * ssr_streak_offset(0.0, jitter)) * 0.40
        + scene_level(hit_uv + spacing_uv * ssr_streak_offset(1.0, jitter)) * 0.24
        + scene_level(hit_uv + spacing_uv * ssr_streak_offset(2.0, jitter)) * 0.06;
}

SsrSample ssr_label(SsrSample djk_sample, bool use_label, float3 colour) {
    if (!use_label) {
        return djk_sample;
    }
    var labelled : SsrSample = {};
    labelled.radiance = colour;
    labelled.weight = 1.0;
    return labelled;
}

float ssr_dry_gloss(float roughness) {
    return 1.0 - smoothstep(0.18, 0.95, roughness);
}

float ssr_min_dry_gloss(uint quality) {
    if (quality >= 4u) { return 0.30; }
    if (quality >= 3u) { return 0.55; }
    return 0.70;
}

bool ssr_weather_possible() {
    return (weather_surface.amount_distance.x > 0.001 || weather_surface.puddle.x > 0.001)
        && weather_surface.occlusion_size.z != 0u
        && weather_surface.occlusion_size.x != 0u
        && weather_surface.occlusion_size.y != 0u;
}

SsrSample current_ssr(float2 uv, float centre_depth, float2 frag_coord, float4 reflection_policy) {
    var result : SsrSample = {};
    result.radiance = float3(0.0);
    result.weight = 0.0;
    if (!valid_depth(centre_depth)) {
        return result;
    }

    let packed_quality = uint(settings.previous_camera_pos.w + 0.5);
    let quality = packed_quality & 7u;

    let label_march = packed_quality >= 56u && packed_quality < 64u;

    let fixed_jitter = packed_quality >= 64u && packed_quality < 72u;

    let label_normal = packed_quality >= 72u && packed_quality < 80u;
    if (quality < 2u) {
        return result;
    }

    if (reflection_policy.x < 0.5) {
        return ssr_label(result, label_march, float3(0.15, 0.15, 0.15));
    }

    if (quality >= 3u && reflection_policy.y >= 0.5) {

        return ssr_label(result, label_march, float3(1.0, 1.0, 1.0));
    }

    let world = world_position(uv, centre_depth);
    let geometric_normal = surface_normal(uv, centre_depth);
    if (label_normal) {
        return ssr_label(result, true, geometric_normal * 0.5 + float3(0.5));
    }
    let weather = ssr_weather(world, geometric_normal);
    let wetness = weather.wetness;
    let puddle = weather.puddle;

    let dry_gloss = ssr_dry_gloss(reflection_policy.z);
    let weather_reflective = wetness > 0.01 || puddle > 0.01;
    if (!weather_reflective && dry_gloss < ssr_min_dry_gloss(quality)) {
        return ssr_label(result, label_march, float3(0.25, 0.0, 0.0));
    }

    let high_quality = weather_surface.look.z > 0.5;
    let water = smoothstep(0.05, 0.85, puddle);
    let upward = smoothstep(0.25, 0.90, geometric_normal.y);

    var normal = normalize(lerp(
        geometric_normal,
        float3(0.0, 1.0, 0.0),
        clamp(wetness * upward * 0.14, 0.0, 0.92)
    ));
    normal = normalize(lerp(normal, weather.water_normal, water * 0.985));
    if (high_quality && puddle < 0.5 && geometric_normal.y > 0.97) {

        let grain = float2(
            weather_value_noise(world.xz / 9.0),
            weather_value_noise(world.xz / 9.0 + float2(53.1, 17.7))
        ) - float2(0.5);
        normal = normalize(normal + float3(grain.x, 0.0, grain.y) * (0.12 * wetness * upward));
    }
    let view_dir = normalize(settings.camera_pos_time.xyz - world);
    let facing = clamp(dot(normal, view_dir), 0.0, 1.0);
    let grazing = pow(1.0 - facing, 5.0);
    let horizontal = clamp(normal.y * 1.4, 0.0, 1.0);

    let dry_f0 = 0.04 + 0.56 * dry_gloss;
    let dry_fresnel = dry_f0 + (1.0 - dry_f0) * grazing;
    let dry_strength = dry_fresnel * (0.22 + horizontal * 0.18) * dry_gloss;

    let wet_fresnel = 0.02 + 0.98 * grazing;
    let wet_smoothness = lerp(0.72, 0.96, pow(wetness, 1.20));
    let puddle_smoothness = lerp(wet_smoothness, 0.999, water);
    let wet_strength = wetness * wet_fresnel * puddle_smoothness
        * (0.10 + horizontal * 0.56) * weather_surface.look.w;
    let puddle_strength = smoothstep(0.03, 0.75, puddle) * wet_fresnel * (0.44 + horizontal * 0.78);
    let strength = dry_strength + wet_strength + puddle_strength;
    if (strength < 0.01) {
        return ssr_label(result, label_march, float3(0.0, 0.0, 0.35));
    }

    var ray_dir = normalize(reflect(-view_dir, normal));

    let lift = dot(ray_dir, geometric_normal);
    if (lift < 0.05) {
        ray_dir = normalize(ray_dir + geometric_normal * (0.05 - lift));
    }
    let ray_origin = world + geometric_normal * max(4.0, centre_depth * 0.004);
    var linear_steps = 6u;
    var refinement_steps = 2u;
    var distance_scale = 0.75;
    if (quality >= 3u) {
        linear_steps = 10u;
        refinement_steps = 3u;
        distance_scale = 1.0;
    }
    if (quality >= 4u) {
        linear_steps = 16u;
        refinement_steps = 4u;
        distance_scale = 1.25;
    }
    var max_ray_distance = max(216.0, centre_depth * lerp(0.22, lerp(0.28, 0.34, puddle), wetness)) * distance_scale;
    var step_curve = 1.15;
    if (high_quality && weather_reflective) {

        max_ray_distance = max(max_ray_distance, (600.0 + centre_depth * 0.9) * distance_scale);
        step_curve = 1.6;
    }
    let frame = settings.viewport_history.w;
    var jitter = weather_hash12(frag_coord + float2(frame * 17.0, frame * 11.0));
    if (fixed_jitter) {
        jitter = 0.5;
    }

    var miss_t = 0.0;
    var hit_t = 0.0;
    var found_hit = false;
    var left_screen = false;
    for (var i = 0u; i < linear_steps; i = i + 1u) {
        let linear_t = (float(i) + jitter) / float(linear_steps);
        let candidate_t = pow(clamp(linear_t, 0.0, 1.0), step_curve);
        let sample_world = ray_origin + ray_dir * max_ray_distance * candidate_t;
        let projected = project_uv(sample_world);
        if (projected.x <= 0.0 || projected.x >= 1.0 ||
            projected.y <= 0.0 || projected.y >= 1.0) {
            left_screen = true;
            break;
        }
        let sampled_depth = depth_at_uv(projected.xy);
        if (!valid_depth(sampled_depth)) {
            miss_t = candidate_t;
            continue;
        }
        let expected_depth = distance(settings.camera_pos_time.xyz, sample_world);
        let penetration = expected_depth - sampled_depth;

        if (penetration > 0.0) {
            hit_t = candidate_t;
            found_hit = true;
            break;
        }
        miss_t = candidate_t;
    }

    if (!found_hit) {
        if (high_quality && weather_reflective && ray_dir.y > 0.03) {

            let sky_uv = project_uv(ray_origin + ray_dir * 60000.0);
            if (sky_uv.x > 0.0 && sky_uv.x < 1.0 && sky_uv.y > 0.0 && sky_uv.y < 1.0
                && !valid_depth(depth_at_uv(sky_uv.xy))) {
                let edge = min(min(sky_uv.x, 1.0 - sky_uv.x), min(sky_uv.y, 1.0 - sky_uv.y));
                result.radiance = scene_level(sky_uv.xy);
                let max_sky_weight = lerp(lerp(0.42, 0.60, wetness), 0.92, smoothstep(0.05, 0.80, puddle));
                result.weight = clamp(strength * smoothstep(0.01, 0.10, edge), 0.0, max_sky_weight);
            }
        }
        return ssr_label(
            result,
            label_march,
            select(bool3(result.weight > 0.0), float3(1.0, 0.55, 0.0), select(bool3(left_screen), float3(0.45, 0.20, 0.0), float3(1.0, 0.0, 0.0)))
        );
    }

    var lo = miss_t;
    var hi = hit_t;
    for (var step = 0u; step < refinement_steps; step = step + 1u) {
        let mid = (lo + hi) * 0.5;
        let sample_world = ray_origin + ray_dir * max_ray_distance * mid;
        let projected = project_uv(sample_world);
        if (projected.x <= 0.0 || projected.x >= 1.0 ||
            projected.y <= 0.0 || projected.y >= 1.0) {
            hi = mid;
            continue;
        }
        let sampled_depth = depth_at_uv(projected.xy);
        if (!valid_depth(sampled_depth)) {
            lo = mid;
            continue;
        }
        let expected_depth = distance(settings.camera_pos_time.xyz, sample_world);
        let penetration = expected_depth - sampled_depth;
        if (penetration > 0.0) {
            hi = mid;
        } else {
            lo = mid;
        }
    }

    let final_world = ray_origin + ray_dir * max_ray_distance * hi;
    let hit_projection = project_uv(final_world);
    if (hit_projection.x <= 0.0 || hit_projection.x >= 1.0 ||
        hit_projection.y <= 0.0 || hit_projection.y >= 1.0) {
        return ssr_label(result, label_march, float3(1.0, 0.0, 1.0));
    }

    let final_depth = depth_at_uv(hit_projection.xy);
    if (!valid_depth(final_depth)) {
        return ssr_label(result, label_march, float3(0.0, 1.0, 1.0));
    }
    let expected_final_depth = distance(settings.camera_pos_time.xyz, final_world);
    let final_penetration = expected_final_depth - final_depth;

    let residual_span = (hi - lo) * max_ray_distance;
    let thickness = max(max(18.0, expected_final_depth * 0.008), residual_span);
    if (final_penetration <= 0.0 || final_penetration >= thickness) {
        return ssr_label(result, label_march, float3(1.0, 1.0, 0.0));
    }
    if (label_march) {
        return ssr_label(result, true, float3(0.0, 1.0, 0.0));
    }

    let edge_distance = min(
        min(hit_projection.x, 1.0 - hit_projection.x),
        min(hit_projection.y, 1.0 - hit_projection.y)
    );

    let edge_fade = smoothstep(0.0, 0.24, edge_distance);

    let travel_fade = select(high_quality && weather_reflective, 1.0 - hi * hi, 1.0 - hi);
    result.radiance = scene(hit_projection.xy);

    let film_streak = clamp(wetness, 0.0, 1.0) * (1.0 - water) * weather_surface.look.y;
    if (high_quality && film_streak > 0.01) {

        let patchiness = 0.6 + 0.8 * weather_value_noise(world.xz / 140.0);
        let length_px = settings.viewport_history.y * 0.030 * film_streak * patchiness;
        result.radiance = ssr_streaked_scene(hit_projection.xy, final_world, length_px, jitter);
    }
    let max_weight = lerp(lerp(0.42, 0.60, wetness), 0.92, smoothstep(0.05, 0.80, puddle));
    result.weight = clamp(strength * travel_fade * edge_fade, 0.0, max_weight);
    return result;
}

SsrSample temporal_ssr(float2 uv, float centre_depth, SsrSample current) {
    if (settings.viewport_history.z <= 0.5 || !valid_depth(centre_depth)) {
        return current;
    }

    let world = world_position(uv, centre_depth);
    let reprojection = previous_uv(world);
    if (reprojection.x <= 0.0 || reprojection.x >= 1.0 ||
        reprojection.y <= 0.0 || reprojection.y >= 1.0) {
        return current;
    }

    let previous_depth = history_depth_at_uv(reprojection.xy);
    if (!valid_depth(previous_depth)) {
        return current;
    }
    let expected_previous_depth = distance(settings.previous_camera_pos.xyz, world);
    let depth_tolerance = max(10.0, expected_previous_depth * 0.018);
    if (abs(previous_depth - expected_previous_depth) > depth_tolerance) {
        return current;
    }

    var previous = history_radiance_texture.Sample(scene_sampler, reprojection.xy);
    let history_dims = float2(djk_dimensions(history_radiance_texture));
    let motion_pixels = length((reprojection.xy - uv) * history_dims);
    var history_weight = clamp(0.90 - motion_pixels * 0.055, 0.0, 0.90);

    if (current.weight > 0.001 && previous.a <= 0.001) {
        history_weight = 0.0;
    } else if (current.weight <= 0.001) {
        history_weight *= 0.68;
    }

    if (current.weight > 0.001 && previous.a > 0.001) {

        let current_luma = dot(current.radiance, float3(0.2126, 0.7152, 0.0722));
        let previous_luma = dot(previous.rgb, float3(0.2126, 0.7152, 0.0722));
        let max_luma = current_luma * 3.5 + 0.20;
        if (previous_luma > max_luma && previous_luma > 1e-5) {
            previous = float4(previous.rgb * (max_luma / previous_luma), previous.a);
        }
    }

    var result : SsrSample = {};
    result.radiance = lerp(current.radiance, previous.rgb, history_weight);
    result.weight = lerp(current.weight, previous.a, history_weight);
    return result;
}

[shader("fragment")]
SsrFragmentOut fs_main(VertexOut input) {
    var djk_out : SsrFragmentOut = {};

    let packed_quality = uint(settings.previous_camera_pos.w + 0.5);
    let quality = packed_quality & 7u;
    let debug_reason = packed_quality >= 56u && packed_quality < 64u;
    let debug_normal = packed_quality >= 72u && packed_quality < 80u;
    let reflection_policy = reflection_policy_at_uv(input.uv);
    if (!debug_reason && !debug_normal && quality >= 2u) {
        if (reflection_policy.x < 0.5 ||
            (quality >= 3u && reflection_policy.y >= 0.5) ||
            (!ssr_weather_possible() &&
             ssr_dry_gloss(reflection_policy.z) < ssr_min_dry_gloss(quality))) {
            djk_out.radiance = float4(0.0);
            djk_out.depth = 0.0;
            return djk_out;
        }
    }

    if (!ssr_frontmost_at_uv(input.uv)) {
        djk_out.radiance = float4(0.0);
        djk_out.depth = 0.0;
        return djk_out;
    }
    let centre_depth = depth_at_uv(input.uv);
    if (!valid_depth(centre_depth)) {
        djk_out.radiance = float4(0.0);
        djk_out.depth = 0.0;
        return djk_out;
    }

    let current = current_ssr(input.uv, centre_depth, input.position.xy, reflection_policy);
    let resolved = temporal_ssr(input.uv, centre_depth, current);

    djk_out.radiance = float4(max(resolved.radiance, float3(0.0)), clamp(resolved.weight, 0.0, 0.94));
    djk_out.depth = centre_depth;
    return djk_out;
}

struct WeatherSurfaceSettings {
    float4 amount_distance;
    float4 puddle;
    float4 occlusion_uv;
    uint4 occlusion_size;
    float4 look;
    float4 film_fade;
    float4 sun_direction;
    float4 sun_radiance;
    float4 wind;
    float4 wake_info;
    float4 wake_a[24];
    float4 wake_b[24];
};

static const float WEATHER_NO_COVER = -1.0e19;
static const float WEATHER_PI = 3.14159265359;

float weather_hash12(float2 p) {
    let p3 = frac(float3(p.x, p.y, p.x) * 0.1031);
    let q = p3 + float3(dot(p3, p3.yzx + float3(33.33)));
    return frac((q.x + q.y) * q.z);
}

float2 weather_hash22(float2 p) {
    return float2(
        weather_hash12(p + float2(17.17, 3.11)),
        weather_hash12(p + float2(5.73, 41.91))
    );
}

float weather_value_noise(float2 p) {
    let cell = floor(p);
    let f = frac(p);
    let u = f * f * f * (f * (f * 6.0 - float2(15.0)) + float2(10.0));
    let n00 = weather_hash12(cell);
    let n10 = weather_hash12(cell + float2(1.0, 0.0));
    let n01 = weather_hash12(cell + float2(0.0, 1.0));
    let n11 = weather_hash12(cell + float2(1.0, 1.0));
    return lerp(lerp(n00, n10, u.x), lerp(n01, n11, u.x), u.y);
}

float weather_relief(float2 world_xz) {
    let rotation = float2x2(0.8, 0.6, -0.6, 0.8);
    var p = world_xz / 210.0;
    let n0 = weather_value_noise(p);
    p = mul(p, rotation) * 2.37 + float2(17.3, 5.1);
    let n1 = weather_value_noise(p);
    p = mul(p, rotation) * 2.41 + float2(3.7, 11.9);
    let n2 = weather_value_noise(p);
    return 0.62 * n0 + 0.26 * n1 + 0.12 * n2;
}

float weather_puddle_cluster(float2 world_xz) {
    return weather_value_noise(world_xz / 900.0 + float2(31.7, 7.3));
}

struct WeatherField {
    float exposure;
    float flat_area;
    float basin;
};

WeatherField weather_default_field() {
    var field : WeatherField = {};
    field.exposure = 1.0;
    field.flat_area = 0.0;
    field.basin = 0.0;
    return field;
}

float weather_exposure_from_cover(float cover_y, float surface_y) {
    if (cover_y <= WEATHER_NO_COVER) {
        return 1.0;
    }
    return 1.0 - smoothstep(6.0, 24.0, cover_y - surface_y);
}

float4 weather_field_load(Texture2D<float4> field, int2 texel) {
    let dims = djk_dimensions(field);
    let last = int2(int(dims.x) - 1, int(dims.y) - 1);
    return djk_load(field, clamp(texel, int2(0), last), 0);
}

float weather_slope_slack(float normal_y, float texel_units) {
    let ny = clamp(normal_y, 0.0, 1.0);
    if (ny < 0.25) {
        return 0.0;
    }
    let tangent = sqrt(max(1.0 - ny * ny, 0.0)) / ny;
    return min(tangent * texel_units * 1.5, 40.0);
}

static const float WEATHER_SHELTER_GAIN = 2.0;

float4 weather_shelter_load(Texture2D<float4> field, int2 texel) {
    let dims = djk_dimensions(field, 1);
    let last = int2(int(dims.x) - 1, int(dims.y) - 1);
    return djk_load(field, clamp(texel, int2(0), last), 1);
}

float weather_shelter_window(float4 stats, float cover_y) {
    let beneath_all = smoothstep(6.0, 24.0, stats.y - cover_y);
    let beneath_some = smoothstep(6.0, 24.0, stats.x - cover_y);
    return lerp(stats.z, 1.0, beneath_all) * beneath_some;
}

WeatherField weather_sample_field(Texture2D<float4> field, float3 world, float2 min_xz, float2 inverse_extent, float normal_y) {
    var result = weather_default_field();
    let uv = (world.xz - min_xz) * inverse_extent;
    if (any(uv <= float2(0.0)) || any(uv >= float2(1.0))) {
        return result;
    }
    let dims = float2(djk_dimensions(field));
    let position = uv * dims - float2(0.5);
    let base = int2(floor(position));
    let blend = frac(position);

    let s00 = weather_field_load(field, base);
    let s10 = weather_field_load(field, base + int2(1, 0));
    let s01 = weather_field_load(field, base + int2(0, 1));
    let s11 = weather_field_load(field, base + int2(1, 1));

    let cover_y = world.y + weather_slope_slack(normal_y, 1.0 / max(inverse_extent.x * dims.x, 1.0e-6));
    let e00 = weather_exposure_from_cover(s00.x, cover_y);
    let e10 = weather_exposure_from_cover(s10.x, cover_y);
    let e01 = weather_exposure_from_cover(s01.x, cover_y);
    let e11 = weather_exposure_from_cover(s11.x, cover_y);
    result.exposure = lerp(lerp(e00, e10, blend.x), lerp(e01, e11, blend.x), blend.y);

    if (djk_num_levels(field) > 1u) {

        let soft_cover_y = world.y + weather_slope_slack(normal_y, 32.0);
        let shelter_position = uv * float2(djk_dimensions(field, 1)) - float2(0.5);
        let shelter_base = int2(floor(shelter_position));
        let shelter_blend = frac(shelter_position);
        let w00 = weather_shelter_window(weather_shelter_load(field, shelter_base), soft_cover_y);
        let w10 = weather_shelter_window(weather_shelter_load(field, shelter_base + int2(1, 0)), soft_cover_y);
        let w01 = weather_shelter_window(weather_shelter_load(field, shelter_base + int2(0, 1)), soft_cover_y);
        let w11 = weather_shelter_window(weather_shelter_load(field, shelter_base + int2(1, 1)), soft_cover_y);
        let shelter = lerp(lerp(w00, w10, shelter_blend.x), lerp(w01, w11, shelter_blend.x), shelter_blend.y);
        result.exposure = min(result.exposure, 1.0 - clamp(shelter * WEATHER_SHELTER_GAIN, 0.0, 1.0));
    }

    let m00 = 1.0 - smoothstep(6.0, 20.0, abs(s00.y - world.y));
    let m10 = 1.0 - smoothstep(6.0, 20.0, abs(s10.y - world.y));
    let m01 = 1.0 - smoothstep(6.0, 20.0, abs(s01.y - world.y));
    let m11 = 1.0 - smoothstep(6.0, 20.0, abs(s11.y - world.y));
    result.flat_area = lerp(
        lerp(s00.z * m00, s10.z * m10, blend.x),
        lerp(s01.z * m01, s11.z * m11, blend.x),
        blend.y
    );
    result.basin = lerp(
        lerp(s00.w * m00, s10.w * m10, blend.x),
        lerp(s01.w * m01, s11.w * m11, blend.x),
        blend.y
    );
    return result;
}

struct WeatherPuddle {
    float coverage;
    float depth;
    float damp;
};

WeatherPuddle weather_puddle_shape(WeatherField field, float2 world_xz, float accumulation, float scatter_amount) {
    var puddle : WeatherPuddle = {};
    puddle.coverage = 0.0;
    puddle.depth = 0.0;
    puddle.damp = 0.0;

    var level = 0.0;
    if (field.basin > 0.001) {
        level = field.basin * (0.14 + 1.6 * accumulation);
    }
    if (field.flat_area > 0.02 && scatter_amount > 0.01) {
        let eligibility = smoothstep(0.05, 0.6, field.flat_area);
        let amount = sqrt(smoothstep(0.0, 1.0, scatter_amount));
        let cluster = weather_puddle_cluster(world_xz);
        let scatter_level = amount * (0.235 + 0.15 * accumulation + (cluster - 0.5) * 0.14);
        level = max(level, scatter_level * eligibility);
    }
    if (level <= 0.001) {
        return puddle;
    }

    let submerged = level - weather_relief(world_xz);

    puddle.coverage = smoothstep(0.0, 0.055, submerged);
    puddle.depth = clamp(submerged / 0.10, 0.0, 1.0);

    puddle.damp = smoothstep(-0.18, 0.0, submerged);
    return puddle;
}

float2 weather_ripple_ring(float2 world_xz, float time_seconds, float2 uv_offset, float phase_offset, float cell_size) {
    let uv = world_xz / cell_size + uv_offset;
    let cell = floor(uv);
    let local = frac(uv);
    let random = weather_hash22(cell + uv_offset * 19.0);

    let centre = float2(0.30) + random * 0.40;
    let delta = local - centre;
    let dist = max(length(delta), 0.001);

    let age = frac(time_seconds * (0.52 * 96.0 / cell_size) + phase_offset
        + weather_hash12(cell + uv_offset * 31.0));
    let radius = lerp(0.03, 0.27, age);
    let behind = radius - dist;
    let packet = smoothstep(-0.03, 0.02, behind) * (1.0 - smoothstep(0.10, 0.30, behind));
    let birth = smoothstep(0.0, 0.06, age);
    let fade = 1.0 - smoothstep(0.55, 1.0, age);
    return (delta / dist) * (cos(behind * 46.0) * packet * birth * fade);
}

float2 weather_capillary_gradient(float2 world_xz, float time_seconds, float2 wind, float rain_strength) {
    let shimmer = float2(
        sin(world_xz.x * 0.092 + world_xz.y * 0.037 + time_seconds * 2.7)
            + 0.55 * sin(world_xz.y * 0.121 - time_seconds * 3.2),
        cos(world_xz.y * 0.086 - world_xz.x * 0.031 - time_seconds * 2.9)
            + 0.50 * cos(world_xz.x * 0.115 + time_seconds * 3.5)
    ) * (0.07 * rain_strength);

    let speed = length(wind);
    let drive = clamp(speed / 500.0, 0.0, 1.0);
    if (drive <= 0.001) {
        return shimmer;
    }
    let direction = wind / speed;
    let along = dot(world_xz, direction);
    let across = dot(world_xz, float2(-direction.y, direction.x));
    let phase = along * 0.16 - time_seconds * (2.0 + 5.0 * drive)
        + sin(across * 0.05 + time_seconds * 0.3) * 1.5;
    let chop = 0.6 * cos(phase)
        + 0.4 * cos(along * 0.23 - time_seconds * (3.2 + 7.0 * drive) + across * 0.11);
    return shimmer + direction * (chop * (0.03 + 0.20 * drive));
}

float2 weather_water_gradient(float2 world_xz, float time_seconds, float rain_strength, float2 wind, float detail) {
    let weights = clamp(
        (float4(rain_strength) - float4(0.0, 0.25, 0.50, 0.75)) * 4.0,
        float4(0.0),
        float4(1.0)
    );
    var rings = float2(0.0);
    if (weights.x > 0.0) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.25,  0.00), 0.00, 30.0) * weights.x;
    }
    if (weights.y > 0.0) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2(-0.55,  0.30), 0.31, 26.0) * weights.y;
    }
    if (weights.z > 0.0) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.60,  0.85), 0.57, 34.0) * weights.z;
    }
    if (weights.w > 0.0) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.50, -0.75), 0.79, 22.0) * weights.w;
    }

    let fine = clamp((rain_strength - 0.06) * 2.4, 0.0, 1.0) * clamp(detail, 0.0, 1.0);
    if (fine > 0.001) {
        rings += weather_ripple_ring(world_xz, time_seconds, float2( 0.13,  0.41), 0.17, 16.0) * (fine * 0.55);
        rings += weather_ripple_ring(world_xz, time_seconds, float2(-0.37, -0.22), 0.63, 13.0) * (fine * 0.45);
    }
    return rings + weather_capillary_gradient(world_xz, time_seconds, wind, rain_strength);
}

float3 weather_water_normal(float2 gradient, float gain) {
    return normalize(float3(-gradient.x * gain, 1.0, -gradient.y * gain));
}

float weather_wake_kind_scale(float kind) {
    if (kind > 1.5) {
        return 1.7;
    }
    if (kind > 0.5) {
        return 0.55;
    }
    return 1.0;
}

float water_fresnel(float cos_theta, float roughness) {
    let curve = pow(1.0 - clamp(cos_theta, 0.0, 1.0), 5.0 * exp(-2.69 * roughness))
        / (1.0 + 22.7 * pow(roughness, 1.5));
    return lerp(curve, 1.0, 0.02);
}

float water_ggx_distribution(float n_dot_h, float alpha) {
    let a2 = alpha * alpha;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(WEATHER_PI * d * d, 1.0e-6);
}

float water_smith_visibility(float n_dot_l, float n_dot_v, float alpha) {
    let a2 = alpha * alpha;
    let gv = n_dot_l * sqrt(n_dot_v * n_dot_v * (1.0 - a2) + a2);
    let gl = n_dot_v * sqrt(n_dot_l * n_dot_l * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1.0e-5);
}

float water_specular(float3 normal, float3 view_direction, float3 light_direction, float roughness) {
    let n_dot_l = max(dot(normal, light_direction), 0.0);
    if (n_dot_l <= 0.0) {
        return 0.0;
    }
    let n_dot_v = max(dot(normal, view_direction), 1.0e-3);
    let half_vector = normalize(light_direction + view_direction);
    let alpha = max(roughness * roughness, 0.002);

    let grazing = 1.0 - max(dot(half_vector, view_direction), 0.0);
    let grazing2 = grazing * grazing;
    let fresnel = 0.02 + 0.98 * grazing2 * grazing2 * grazing;
    return water_ggx_distribution(max(dot(normal, half_vector), 0.0), alpha)
        * water_smith_visibility(n_dot_l, n_dot_v, alpha)
        * fresnel * n_dot_l;
}

float2 weather_wake_gradient(float3 world) {
    let count = min(uint(weather_surface.wake_info.x), 24u);
    var gradient = float2(0.0);
    if (count == 0u) {
        return gradient;
    }
    let lifetime = max(weather_surface.wake_info.y, 0.01);
    let full_radius = weather_surface.wake_info.z * lifetime * 0.5;
    let now = weather_surface.wake_info.w;
    for (var i = 0u; i < count; i = i + 1u) {
        let position = weather_surface.wake_a[i];
        let shape = weather_surface.wake_b[i];
        let age = now - position.w;
        if (age < 0.0 || age > lifetime || abs(world.y - position.y) > 24.0) {
            continue;
        }
        let scale = weather_wake_kind_scale(shape.w);
        let progress = age / lifetime;
        let ease = 1.0 - (1.0 - progress) * (1.0 - progress);
        let radius = full_radius * scale * ease;
        let offset = world.xz - position.xz;
        let squared = dot(offset, offset);
        let reach = radius + 6.0;
        if (squared > reach * reach) {
            continue;
        }
        let dist = max(sqrt(squared), 0.001);
        let behind = radius - dist;
        let wavelength = 16.0 * sqrt(scale);
        let packet = smoothstep(-3.0, 2.0, behind)
            * (1.0 - smoothstep(wavelength * 1.2, wavelength * 3.2, behind));
        let fade = 1.0 - progress;
        let envelope = shape.x * fade * fade * smoothstep(0.0, 0.05, progress);
        gradient += (offset / dist) * (cos(behind * 6.28318530718 / wavelength) * packet * envelope * 2.6);
    }
    return gradient;
}
