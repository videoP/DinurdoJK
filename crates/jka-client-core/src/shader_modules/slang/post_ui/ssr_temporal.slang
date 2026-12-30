// Translation of the composed ssr_temporal WGSL. Matrices are WGSL column arrays.
// No snow melt globals here (see weather_cover.slang).
#define DJK_NO_WEATHER_MELT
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
#include "djk_shared/helpers__transform_f7bf658f85bc.slang"
struct SsrSample {
    float3 radiance;
    float weight;
};

struct SsrFragmentOut {
    float4 radiance : SV_Target0;
    float depth : SV_Target1;
};
#include "djk_shared/interface__vs_main_e284e91dda9c.slang"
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
#include "djk_shared/screen__depth_at_uv_3981d348f1e8.slang"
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
    let normal_y = normalize(normal).y;
    let accumulation = clamp(weather_surface.puddle.x, 0.0, 1.0);
    let can_pool = accumulation > 0.001 && normal_y > 0.75;
    if (!can_pool && (weather_surface.amount_distance.x <= 0.0 ||
        distance_weight <= 0.0 || normal_y <= -0.45)) return result;
    let bounds = weather_surface.occlusion_uv;
    let exposure = weather_block_exposure(weather_occlusion_height, world, bounds.xy, bounds.zw);
    let field = weather_read_field(weather_occlusion_height, world, bounds.xy, bounds.zw,
        normal_y, weather_surface.amount_distance.x > 0.0, can_pool, exposure);
    if (field.exposure <= 0.0) return result;

    let orientation = smoothstep(-0.45, 0.12, normal_y);
    var wetness = clamp(weather_surface.amount_distance.x * weather_surface.amount_distance.w
        * distance_weight * field.exposure * orientation, 0.0, 1.0);

    if (can_pool && field.exposure > 0.001) {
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

static const int SSR_STREAK_TAPS = 8;
static const float SSR_STREAK_GOLDEN = 0.6180339887;

// Smear of a wet film along the screen vertical. Each tap moves through its own eighth of the
// streak from frame to frame, so the history blends the taps instead of showing copies.
float3 ssr_streaked_scene(float2 hit_uv, float3 hit_world, float receiver_distance, float length_px, float jitter) {
    let viewport = max(settings.viewport_history.xy, float2(1.0));
    let axis_px = (project_uv(hit_world + float3(0.0, 96.0, 0.0)).xy - hit_uv) * viewport;
    let axis_length = length(axis_px);
    if (length_px < 1.0 || axis_length < 0.5) {
        return scene_level(hit_uv);
    }
    let half_uv = axis_px / axis_length * (length_px * 0.5) / viewport;
    var sum = scene_level(hit_uv) * 0.5;
    var total = 0.5;
    [unroll] for (int tap = 0; tap < SSR_STREAK_TAPS; tap++) {
        let index = float(tap);
        let along = (index + frac(jitter + index * SSR_STREAK_GOLDEN)) * (2.0 / float(SSR_STREAK_TAPS)) - 1.0;
        let uv = hit_uv + half_uv * along;
        if (any(uv <= 0.0) || any(uv >= 1.0)) { continue; }
        // Nothing in front of the wet surface is in its reflection.
        let depth = depth_at_uv(uv);
        if (valid_depth(depth) && depth < receiver_distance * 0.9) { continue; }
        let radiance = scene_level(uv);
        let weight = exp(-3.0 * along * along);
        // Lamps are clipped to white in the scene: give their streak back some of the light.
        let lamp = smoothstep(0.7, 1.0, dot(radiance, float3(0.2126, 0.7152, 0.0722)));
        sum += min(radiance, float3(4.0)) * (weight * (1.0 + 1.5 * lamp));
        total += weight;
    }
    return sum / total;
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

    // look.y: r_rainStreaks.
    let film_streak = clamp(wetness, 0.0, 1.0) * (1.0 - water) * weather_surface.look.y;
    if (high_quality && film_streak > 0.01) {

        let patchiness = 0.6 + 0.8 * weather_value_noise(world.xz / 140.0);
        let length_px = settings.viewport_history.y * min(0.10 * film_streak * patchiness, 0.25);
        result.radiance = ssr_streaked_scene(hit_projection.xy, final_world, centre_depth, length_px, jitter);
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
#include "djk_shared/simulation__WeatherSurfaceSettings_93295944df02.slang"

static const float WEATHER_NO_COVER = -1.0e19;
static const float WEATHER_PI = 3.14159265359;
#include "djk_shared/simulation__weather_hash12_cde838ef3e67.slang"

struct WeatherField {
    float exposure;
    float flat_area;
    float basin;
};
#include "djk_shared/simulation__weather_default_field_a2e146fa32ff.slang"

static const float WEATHER_SHELTER_GAIN = 2.0;
#include "djk_shared/simulation__weather_shelter_load_994cc392bf57.slang"

struct WeatherPuddle {
    float coverage;
    float depth;
    float damp;
};
#include "djk_shared/simulation__weather_puddle_shape_d31b39d91dd3.slang"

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
