// Translation of the composed ssao_temporal WGSL. Matrices are WGSL column arrays.
#include "post_translation_ops.slang"
struct SsaoTemporalSettings {
    float4 viewport_history;
    float4 camera_pos_time;
    float4 previous_camera_pos;
    float4 view_proj[4];
    float4 inv_view_proj[4];
    float4 prev_view_proj[4];
};

[[vk::binding(0, 0)]] Texture2D<float4> linear_depth_texture : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> history_texture : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState history_sampler : register(s2, space0);
[[vk::binding(3, 0)]] ConstantBuffer<SsaoTemporalSettings> settings : register(b3, space0);
#include "djk_shared/helpers__transform_f7bf658f85bc.slang"
static const float AO_RADIUS_WORLD = 96.0;
static const float AO_STRENGTH = 0.88;
static const float AO_MAX_PIXEL_RADIUS = 96.0;
static const uint SLICE_COUNT = 2u;
static const uint SAMPLES_PER_SIDE = 4u;
// Sine of the angle a sample must clear above the surface, so a flat surface does not occlude itself.
static const float AO_HORIZON_BIAS = 0.03;
static const uint SECTOR_COUNT = 32u;
static const float PI = 3.14159265358979323846;
#include "djk_shared/interface__vs_main_e284e91dda9c.slang"
bool valid_depth(float depth) {
    return depth > 0.0 && depth < 999999.0;
}
float2 clamp_uv(float2 uv) {
    return clamp(uv, float2(0.000001), float2(0.999999));
}

float depth_at_pixel(int2 pixel) {
    let dims = djk_dimensions(linear_depth_texture, 0);
    let max_pixel = int2(int(dims.x) - 1, int(dims.y) - 1);
    return djk_load(linear_depth_texture, clamp(pixel, int2(0), max_pixel), 0).x;
}

float depth_at_uv(float2 uv) {
    let dims = djk_dimensions(linear_depth_texture, 0);
    let dims_f = float2(float(dims.x), float(dims.y));
    let pixel = int2(floor(clamp_uv(uv) * dims_f));
    return depth_at_pixel(pixel);
}

// r_aoHalfRes: each target pixel stands for the first full-resolution pixel of its 2x2 block.
bool half_resolution() {
    return settings.previous_camera_pos.w > 0.5;
}

float3 world_ray(float2 uv) {
    let safe_uv = clamp_uv(uv);
    
    let ndc = float4(safe_uv.x * 2.0 - 1.0, 1.0 - safe_uv.y * 2.0, 0.0, 1.0);
    var world_far = transform(settings.inv_view_proj, ndc);
    world_far = world_far / max(abs(world_far.w), 1e-6);
    return normalize(world_far.xyz - settings.camera_pos_time.xyz);
}

float3 world_position(float2 uv, float depth) {
    return settings.camera_pos_time.xyz + world_ray(uv) * depth;
}
float interleaved_gradient_noise(float2 pixel, float frame) {

    let p = pixel + float2(frame * 17.0, frame * 29.0);
    return frac(52.9829189 * frac(dot(p, float2(0.06711056, 0.00583715))));
}

float3 choose_depth_neighbor(int2 centre_pixel, int2 axis, float centre_depth) {
    let d_negative = depth_at_pixel(centre_pixel - axis);
    let d_positive = depth_at_pixel(centre_pixel + axis);
    var sign = 1.0;
    var chosen_depth = d_positive;
    if (!valid_depth(d_positive) ||
        (valid_depth(d_negative) && abs(d_negative - centre_depth) < abs(d_positive - centre_depth))) {
        sign = -1.0;
        chosen_depth = d_negative;
    }
    if (!valid_depth(chosen_depth)) {
        chosen_depth = centre_depth;
    }
    return float3(sign, chosen_depth, 0.0);
}

struct SurfaceFrame {
    float3 centre_world;
    float centre_depth;
    float3 view_ray;
    float3 normal;
    float3 screen_x_world;
    float3 screen_y_world;
    float world_per_pixel;
    // Camera ray at a pixel position, before normalizing: ray_origin + ray_x * x + ray_y * y.
    float3 ray_origin;
    float3 ray_x;
    float3 ray_y;
};

float3 camera_to_far(float2 ndc) {
    let far = transform(settings.inv_view_proj, float4(ndc, 0.0, 1.0));
    return far.xyz / max(abs(far.w), 1e-6) - settings.camera_pos_time.xyz;
}

SurfaceFrame reconstruct_surface_frame(float2 uv, float centre_depth) {
    let full_dims = max(settings.viewport_history.xy, float2(1.0));
    let texel = 1.0 / full_dims;
    let centre_pixel = int2(floor(clamp_uv(uv) * full_dims));
    let x_pick = choose_depth_neighbor(centre_pixel, int2(1, 0), centre_depth);
    let y_pick = choose_depth_neighbor(centre_pixel, int2(0, 1), centre_depth);

    let centre_ray = world_ray(uv);
    let x_uv = uv + float2(x_pick.x * texel.x, 0.0);
    let y_uv = uv + float2(0.0, y_pick.x * texel.y);
    let x_ray = world_ray(x_uv);
    let y_ray = world_ray(y_uv);

    let camera = settings.camera_pos_time.xyz;
    let centre_world = camera + centre_ray * centre_depth;
    let x_world = camera + x_ray * x_pick.y;
    let y_world = camera + y_ray * y_pick.y;

    var dx = x_world - centre_world;
    var dy = y_world - centre_world;

    dx *= x_pick.x;
    dy *= y_pick.x;

    var normal = normalize(cross(dx, dy));
    let to_camera = -centre_ray;
    if (dot(normal, to_camera) < 0.0) {
        normal = -normal;
    }

    let same_depth_x = (camera + x_ray * centre_depth - centre_world) * x_pick.x;
    let same_depth_y = (camera + y_ray * centre_depth - centre_world) * y_pick.x;
    let world_per_pixel = max(0.5 * (length(same_depth_x) + length(same_depth_y)), 1e-4);

    var frame : SurfaceFrame = {};
    frame.centre_world = centre_world;
    frame.centre_depth = centre_depth;
    frame.view_ray = centre_ray;
    frame.normal = normal;
    frame.screen_x_world = same_depth_x;
    frame.screen_y_world = same_depth_y;
    frame.world_per_pixel = world_per_pixel;
    frame.ray_origin = camera_to_far(float2(-1.0, 1.0));
    frame.ray_x = (camera_to_far(float2(1.0, 1.0)) - frame.ray_origin) * texel.x;
    frame.ray_y = (camera_to_far(float2(-1.0, -1.0)) - frame.ray_origin) * texel.y;
    return frame;
}

uint quantized_edge(float cdf, float group_jitter) {

    let scaled = clamp(cdf, 0.0, 1.0) * float(SECTOR_COUNT);
    return uint(clamp(floor(scaled + group_jitter), 0.0, float(SECTOR_COUNT)));
}

uint sector_interval_mask(uint start_edge, uint end_edge) {

    if (start_edge >= end_edge) {
        return 0u;
    }

    var from_start = 0u;
    if (start_edge < 32u) {
        from_start = 0xffffffffu << start_edge;
    }

    var to_end = 0u;
    if (end_edge >= 32u) {
        to_end = 0xffffffffu;
    } else if (end_edge > 0u) {
        to_end = 0xffffffffu >> (32u - end_edge);
    }

    return from_start & to_end;
}

float2 slice_axis_to_screen_direction(SurfaceFrame frame, float3 slice_axis) {

    let dx = frame.screen_x_world;
    let dy = frame.screen_y_world;
    let xx = dot(dx, dx);
    let xy = dot(dx, dy);
    let yy = dot(dy, dy);
    let det = xx * yy - xy * xy;
    if (abs(det) <= 1e-12) {
        return float2(1.0, 0.0);
    }

    let rhs_x = dot(slice_axis, dx);
    let rhs_y = dot(slice_axis, dy);
    let px = (rhs_x * yy - rhs_y * xy) / det;
    let py = (rhs_y * xx - rhs_x * xy) / det;
    let screen = float2(px, py);
    let len = length(screen);
    if (len <= 1e-6) {
        return float2(1.0, 0.0);
    }
    return screen / len;
}

float3 sample_slice_axis(float3 view_to_camera, float angle) {

    let helper = select(bool3(abs(view_to_camera.z) > 0.95), float3(0.0, 1.0, 0.0), float3(0.0, 0.0, 1.0));
    let tangent = normalize(cross(helper, view_to_camera));
    let bitangent = cross(view_to_camera, tangent);
    return normalize(tangent * cos(angle) + bitangent * sin(angle));
}

float sample_visibility_slice(SurfaceFrame frame, float2 uv, float3 slice_axis, float2 screen_direction,
    float group_jitter, float radial_jitter) {
    let view_to_camera = -frame.view_ray;
    let slice_plane_normal = normalize(cross(view_to_camera, slice_axis));
    let projected_normal = frame.normal -
        slice_plane_normal * dot(frame.normal, slice_plane_normal);
    let projected_len = length(projected_normal);
    if (projected_len <= 1e-5) {
        return 1.0;
    }

    let angular_tangent = cross(slice_plane_normal, projected_normal);
    let sin_n = clamp(dot(angular_tangent, view_to_camera) / projected_len, -1.0, 1.0);

    let full_dims = max(settings.viewport_history.xy, float2(1.0));
    let centre_pixel = clamp_uv(uv) * full_dims;
    let radius_pixels = clamp(AO_RADIUS_WORLD / frame.world_per_pixel, 2.0, AO_MAX_PIXEL_RADIUS);

    var sectors = 0u;
    for (var sample_index = 0u; sample_index < SAMPLES_PER_SIDE; sample_index = sample_index + 1u) {
        // Squared spacing as in XeGTAO: contact occlusion needs samples a few pixels away.
        let ordinal = (float(sample_index) + radial_jitter) / float(SAMPLES_PER_SIDE);
        let pixel_distance = max(radius_pixels * ordinal * ordinal, 1.25);

        for (var side = 0u; side < 2u; side = side + 1u) {
            let d = select(side == 1u, 1.0, -1.0);
            let signed_pixels = screen_direction * (pixel_distance * d);
            let sample_full_pixel = centre_pixel + signed_pixels;
            if (sample_full_pixel.x < 0.0 || sample_full_pixel.x >= full_dims.x ||
                sample_full_pixel.y < 0.0 || sample_full_pixel.y >= full_dims.y) {
                continue;
            }

            let sample_pixel = floor(sample_full_pixel);
            let sample_depth = depth_at_pixel(int2(sample_pixel));
            if (!valid_depth(sample_depth)) {
                continue;
            }

            // The ray of the pixel the depth came from, not of the unrounded position.
            let sample_centre = sample_pixel + float2(0.5);
            let sample_ray = normalize(
                frame.ray_origin + frame.ray_x * sample_centre.x + frame.ray_y * sample_centre.y
            );
            let sample_world = settings.camera_pos_time.xyz + sample_ray * sample_depth;
            let delta_front = sample_world - frame.centre_world;
            let sample_distance = length(delta_front);
            if (sample_distance <= 1e-4 || sample_distance > AO_RADIUS_WORLD * 1.35) {
                continue;
            }
            if (dot(frame.normal, delta_front) <= AO_HORIZON_BIAS * sample_distance) {
                continue;
            }

            let thickness = clamp(8.0 + sample_depth * 0.002, 8.0, 28.0);
            let delta_back =
                (sample_world + sample_ray * thickness) - frame.centre_world;

            var horizon_cos = float2(
                dot(normalize(delta_front), view_to_camera),
                dot(normalize(delta_back), view_to_camera)
            );

            if (d < 0.0) {
                horizon_cos = horizon_cos.yx;
            }

            let d05 = d * 0.5;
            var horizon_01 =
                float2((0.5 + 0.5 * sin_n) + d05) -
                float2(d05) * horizon_cos;
            horizon_01 = clamp(horizon_01, float2(0.0), float2(1.0));

            let front_edge = quantized_edge(horizon_01.x, group_jitter);
            let back_edge = quantized_edge(horizon_01.y, group_jitter);
            sectors |= sector_interval_mask(front_edge, back_edge);
        }
    }

    let occluded = float(countbits(sectors)) / float(SECTOR_COUNT);
    return 1.0 - occluded;
}

float current_ssao(float2 uv, float centre_depth) {
    if (!valid_depth(centre_depth)) {
        return 1.0;
    }

    let frame = reconstruct_surface_frame(uv, centre_depth);
    let full_dims = max(settings.viewport_history.xy, float2(1.0));
    let full_pixel = floor(clamp_uv(uv) * full_dims);
    let pixel = half_resolution() ? full_pixel * 0.5 : full_pixel;
    let frame_index = settings.viewport_history.w;
    let noise = interleaved_gradient_noise(pixel, frame_index);
    let view_to_camera = -frame.view_ray;

    let base_angle = frac(noise + frame_index * 0.61803398875) * PI;

    var visibility = 0.0;
    for (var slice_index = 0u; slice_index < SLICE_COUNT; slice_index = slice_index + 1u) {
        let angle = base_angle + float(slice_index) * (PI / float(SLICE_COUNT));
        let slice_axis = sample_slice_axis(view_to_camera, angle);
        let screen_direction = slice_axis_to_screen_direction(frame, slice_axis);
        let jitter = frac(noise + float(slice_index) * 0.38196601125);
        // Separate from the sector jitter, so distance and rounding do not vary together.
        let radial_jitter = frac(jitter * 7.13 + frame_index * 0.7548776662);
        visibility += sample_visibility_slice(
            frame,
            uv,
            slice_axis,
            screen_direction,
            jitter,
            radial_jitter
        );
    }

    visibility /= float(SLICE_COUNT);
    return clamp(1.0 - (1.0 - visibility) * AO_STRENGTH, 0.0, 1.0);
}

float3 previous_uv(float3 world) {
    let clip = transform(settings.prev_view_proj, float4(world, 1.0));
    if (clip.w <= 1e-5) {
        return float3(-1.0, -1.0, -1.0);
    }
    let ndc = clip.xyz / clip.w;
    return float3(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, ndc.z);
}
float temporal_ssao(float2 uv, float centre_depth, float current) {
    if (settings.viewport_history.z <= 0.5 || !valid_depth(centre_depth)) {
        return current;
    }

    let world = world_position(uv, centre_depth);
    let reprojection = previous_uv(world);
    if (reprojection.x <= 0.0 || reprojection.x >= 1.0 ||
        reprojection.y <= 0.0 || reprojection.y >= 1.0) {
        return current;
    }

    var history_uv = reprojection.xy;
    if (half_resolution()) {
        // Texel i holds full pixel 2i.
        history_uv = (reprojection.xy * settings.viewport_history.xy * 0.5 + 0.25) / float2(djk_dimensions(history_texture));
    }
    let previous = history_texture.Sample(history_sampler, history_uv);
    if (!valid_depth(previous.g)) {
        return current;
    }

    let expected_previous_depth = distance(settings.previous_camera_pos.xyz, world);
    let depth_tolerance = max(8.0, expected_previous_depth * 0.015);
    if (abs(previous.g - expected_previous_depth) > depth_tolerance) {
        return current;
    }

    let history_dims = float2(djk_dimensions(history_texture));
    let motion_pixels = length((reprojection.xy - uv) * history_dims);
    let history_weight = clamp(0.90 - motion_pixels * 0.060, 0.0, 0.90);
    
    let previous_ao = clamp(previous.r, current - 0.16, current + 0.16);
    return lerp(current, previous_ao, history_weight);
}

[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
    var uv = input.uv;
    if (half_resolution()) {
        uv = (floor(input.position.xy) * 2.0 + 0.5) / settings.viewport_history.xy;
    }
    let centre_depth = depth_at_uv(uv);
    if (!valid_depth(centre_depth)) {
        return float4(1.0, 0.0, 0.0, 1.0);
    }

    let current = current_ssao(uv, centre_depth);
    let ao = temporal_ssao(uv, centre_depth, current);
    return float4(ao, centre_depth, 0.0, 1.0);
}
