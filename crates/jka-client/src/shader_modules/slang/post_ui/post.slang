// Source: post_settings.wgsl + expanded post.wgsl + weather_surface.wgsl.
// weather.rs::with_post_settings adds post_display and the selected Ninja film library.
// renderer/post/rt_taa.rs::source mutations are selected only by rt_taa.slang.
// WGSL columns are represented by Slang rows; compile -matrix-layout-row-major, use mul(v,m).
// Compile one entry at a time, and pass the exact Rust POST_FEATURES mask for fs_main only.
#include "post_translation_ops.slang"
#ifndef DJK_RT_REGIONAL
#define DJK_RT_REGIONAL 0
#endif
struct PostSettings {
    float4 color;
    float4 aa;
    float4 taa_params;
    float4 scene;
    float4 film;
    float4 grain;
    float4 exposure_controls;
    float4 camera_fx;
    float4 legacy_fog;
    float4 clouds;
    float4 cloud_layer;
    float4 cloud_sun_direction;
    float4 cloud_sun_color;
    float4 cloud_shadow;
    float4 cloud_shaping;
    float4 cloud_sky_ambient;
    float4 cloud_temporal_tuning;
    float4 cloud_variation;
    float4 cloud_temporal;
    float4 cloud_wind_dir;
    float4 cloud_wind_offset;
    float4 cloud_wind_delta;
    float4 cloud_detail_slip;
    float4 cloud_detail_billow;
    float4 rain;
    float4 rain_occlusion;
    float4 weather_look;
    float4 legacy_weather;
    float4 snow_haze;
    float4 underwater;
    float4 cloud_foreground;
    float4 cloud_blades[16];
    float4 camera_pos_time;
    float4 prev_camera_pos_time;
    float4x4 view_proj;
    float4x4 inv_view_proj;
    float4x4 cloud_inv_view_proj;
    float4x4 cloud_prev_view_proj;
    float4x4 prev_view_proj;
    float4x4 motion_prev_view_proj;
};

[[vk::binding(0, 0)]] Texture2D<float4> scene_texture : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState scene_sampler : register(s1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<PostSettings> settings : register(b2, space0);
[[vk::binding(3, 0)]] Texture2D<float4> linear_depth_texture : register(t3, space0);
[[vk::binding(4, 0)]] Texture2D<float4> history_texture : register(t4, space0);
[[vk::binding(5, 0)]] StructuredBuffer<float4> integrated_fog : register(t5, space0);
[[vk::binding(6, 0)]] Texture2D<float4> bloom_half_texture : register(t6, space0);
[[vk::binding(7, 0)]] Texture2D<float4> bloom_quarter_texture : register(t7, space0);
[[vk::binding(8, 0)]] Texture2D<float4> bloom_eighth_texture : register(t8, space0);
[[vk::binding(9, 0)]] Texture3D<float4> color_lut_texture : register(t9, space0);
[[vk::binding(10, 0)]] SamplerState color_lut_sampler : register(s10, space0);
[[vk::binding(11, 0)]] Texture2D<float4> ssao_history_texture : register(t11, space0);
[[vk::binding(12, 0)]] Texture2D<float4> ssr_history_texture : register(t12, space0);
[[vk::binding(13, 0)]] Texture2D<float4> ssr_depth_texture : register(t13, space0);
[[vk::binding(14, 0)]] Texture2D<float4> dof_horizontal_texture : register(t14, space0);
[[vk::binding(15, 0)]] Texture3D<float4> cloud_detail_texture : register(t15, space0);
[[vk::binding(16, 0)]] SamplerState cloud_noise_sampler : register(s16, space0);
[[vk::binding(17, 0)]] Texture2D<float4> cloud_transfer_texture : register(t17, space0);
[[vk::binding(18, 0)]] Texture2D<float4> rain_occlusion_height : register(t18, space0);
[[vk::binding(19, 0)]] Texture2D<float4> rain_haze_mask : register(t19, space0);
[[vk::binding(20, 0)]] Texture2D<float4> cloud_weather_texture : register(t20, space0);
[[vk::binding(21, 0)]] Texture2D<float4> taa_motion_vectors : register(t21, space0);
[[vk::binding(22, 0)]] Texture2D<float> taa_depth : register(t22, space0);
[[vk::binding(23, 0)]] Texture2D<float4> reflection_policy_texture : register(t23, space0);
struct AutoExposureState {
    float exposure_ev;
    float average_luminance;
    float target_ev;
    float reserved;
};
[[vk::binding(24, 0)]] StructuredBuffer<AutoExposureState> auto_exposure_state : register(t24, space0);
[[vk::binding(25, 0)]] Texture2D<float4> ssr_visibility_texture : register(t25, space0);

[[vk::binding(26, 0)]] Texture2D<float> portal_depth_texture : register(t26, space0);
[[vk::binding(27, 0)]] Texture2D<float4> jk2_gamma_lut : register(t27, space0);

#if DJK_RT_REGIONAL
[[vk::binding(0, 2)]] Texture2D<float4> cloud_march_texture : register(t0, space2);
#else
[[vk::binding(0, 1)]] Texture2D<float4> cloud_march_texture : register(t0, space1);
#endif

static const uint FROXEL_X = 80u;
static const uint FROXEL_Y = 45u;
static const uint FROXEL_Z = 48u;
static const float FROXEL_NEAR = 4.0;
static const float FROXEL_FAR = 16384.0;

struct VertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};
[shader("vertex")]
VertexOut vs_main(uint vertex_index : SV_VertexID) {
    var positions : float2[3] = {float2(-1.0, -3.0),
        float2(-1.0, 1.0),
        float2(3.0, 1.0)};
    let p = positions[vertex_index];
    var djk_out : VertexOut = {};
    djk_out.position = float4(p, 0.0, 1.0);
    djk_out.uv = float2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return djk_out;
}

float3 output_dither_srgb8(float3 color, float2 pixel_position) {
    let bayer4 : float[16] = {0.0,  8.0,  2.0, 10.0,
        12.0,  4.0, 14.0,  6.0,
         3.0, 11.0,  1.0,  9.0,
        15.0,  7.0, 13.0,  5.0};
    let x = uint(pixel_position.x) & 3u;
    let y = uint(pixel_position.y) & 3u;
    let ordered = (bayer4[y * 4u + x] + 0.5) / 16.0 - 0.5;
    let clamped = clamp(color, float3(0.0), float3(1.0));
    let luma = clamp(dot(clamped, float3(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    let dark_lsb = 1.0 / (255.0 * 12.92);
    let bright_lsb = 2.275 / 255.0;
    let linear_lsb = lerp(dark_lsb, bright_lsb, sqrt(luma));
    return clamp(color + float3(ordered * linear_lsb), float3(0.0), float3(1.0));
}

float3 output_gamma_color(float3 djk_linear, float gamma) {
    if (settings.snow_haze.z > 1.5) {
        
        return djk_linear;
    }
    if (settings.snow_haze.z > 0.5 && (abs(gamma - 1.0) > 0.001 || settings.snow_haze.w > 0.5)) {
        let uv = (sqrt(clamp(djk_linear, float3(0.0), float3(1.0))) * 1023.0 + float3(0.5)) / 1024.0;
        return float3(
            jk2_gamma_lut.SampleLevel(color_lut_sampler, float2(uv.r, 0.5), 0.0).r,
            jk2_gamma_lut.SampleLevel(color_lut_sampler, float2(uv.g, 0.5), 0.0).r,
            jk2_gamma_lut.SampleLevel(color_lut_sampler, float2(uv.b, 0.5), 0.0).r
        );
    }
    return pow(max(djk_linear, float3(0.0)), float3(1.0 / gamma));
}
float3 post_overbright_gain(float3 color) {
    
    return select(bool3(settings.snow_haze.w > 0.5 && settings.snow_haze.z < 0.5), color * 2.0, color);
}

float luminance(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}
float3 aces_fitted(float3 x) {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp(
        (x * (a * x + float3(b))) / (x * (c * x + float3(d)) + float3(e)),
        float3(0.0),
        float3(1.0)
    );
}

float3 scene(float2 uv) {
    return scene_texture.Sample(scene_sampler, clamp(uv, float2(0.0), float2(1.0))).rgb;
}
#include "post_display.slang"
#ifndef DJK_PRIVATE_FILM
#define DJK_PRIVATE_FILM 0
#endif
#if DJK_PRIVATE_FILM
#include "post_film_private.slang"
#else
#include "post_film_stub.slang"
#endif

float3 display_mapping(float3 color) {
    if (settings.color.y == 5.0) {
        return ninja_demo_film(color);
    }
    if (settings.color.y > 3.5) {
        return bw_agx(bw_display_grade(color, 1.0));
    }
    if (settings.color.y > 0.0 && settings.color.y < 2.0) {
        return lerp(color, aces_fitted(color), settings.color.y);
    }
    return color;
}

float3 native_night_readability(float3 color, float depth) {
    let night = auto_exposure_state[0].reserved * settings.exposure_controls.y;
    if (night <= 0.0) { return color; }
    var world = select(valid_depth(depth), 1.0 - smoothstep(1500.0, 12000.0, depth / 40.0), 0.0);
    
    if (settings.underwater.x > -1e20) { world = 1.0; }
    let shadows = 1.0 - smoothstep(0.02, 0.2, luminance(color));
    return color * exp2(lerp(-0.25, 1.25, world) * night * shadows);
}

float3 native_night_scene(float3 color, float2 uv) {
    if (auto_exposure_state[0].reserved * settings.exposure_controls.y <= 0.0) { return color; }
    
    let dims = djk_dimensions(ssr_visibility_texture);
    let pixel = int2(uv * float2(dims));
    return native_night_readability(color, resolved_scene_radial_depth(pixel));
}

float3 display_scene(float2 uv) {
    var color = native_night_scene(scene(uv), uv)
        * exp2(settings.grain.w + (auto_exposure_state[0].exposure_ev * settings.exposure_controls.x));
    color = display_mapping(color);
    return pow(max(color, float3(0.0)), float3(1.0 / max(settings.color.x, 0.05)));
}

float3 purple_fringe_color(float2 uv, float3 color) {

    let strength = max(settings.film.y, 0.0);
    if (strength <= 0.001) {
        return color;
    }

    let luma = luminance(color);
    let gradient = float2(ddx(luma), ddy(luma));
    let edge = length(gradient);
    let edge_dir = gradient / max(edge, 0.00001);
    let texel = float2(
        1.0 / max(settings.aa.y, 1.0),
        1.0 / max(settings.aa.z, 1.0)
    );

    let near_radius_px = 0.55 + strength * 0.020;
    let far_radius_px = 1.45 + strength * 0.050;
    let near_color = display_scene(uv + edge_dir * texel * near_radius_px);
    let far_color = display_scene(uv + edge_dir * texel * far_radius_px);
    let near_luma = luminance(near_color);
    let far_luma = luminance(far_color);
    let near_delta = max(near_luma - luma, 0.0);
    let far_delta = max(far_luma - luma, 0.0);
    let bright_luma = max(near_luma, far_luma);

    let spill = near_delta * 0.72 + far_delta * 0.28;
    let edge_gate = smoothstep(0.005, 0.080, max(edge, spill));
    let highlight_gate = smoothstep(0.38, 0.92, bright_luma);
    let dark_side_gate = smoothstep(0.003, 0.20, spill);
    let fringe = edge_gate * highlight_gate * dark_side_gate * strength * 0.060;

    let violet = float3(0.16, 0.035, 0.92);
    return color + violet * fringe;
}

float3 apply_rain_grade(float3 color, float amount) {
    if (amount <= 0.001) {
        return color;
    }
    let luma = luminance(color);
    
    var graded = max((color - float3(0.40)) * (1.0 + 0.10 * amount) + float3(0.40), float3(0.0));
    
    let coolness = 1.0 - smoothstep(0.30, 0.95, luma);
    graded += float3(-0.006, 0.004, 0.016) * (coolness * amount);
    
    let chroma = max(graded.r, max(graded.g, graded.b)) - min(graded.r, min(graded.g, graded.b));
    let vivid = smoothstep(0.55, 0.85, chroma) * smoothstep(0.20, 0.50, luma);
    graded = lerp(float3(luminance(graded)), graded, 1.0 + 0.25 * amount * vivid);
    return clamp(graded, float3(0.0), float3(1.0));
}

static const float COLOR_LUT_SIZE = 33.0;

float3 apply_color_lut(float3 color) {
    let strength = clamp(settings.film.w, 0.0, 1.0);
    if (strength <= 0.001) {
        return color;
    }
    let scale = select(settings.color.y > 2.0, max(1.0, max(color.r, max(color.g, color.b))), 1.0);
    let input = clamp(color / scale, float3(0.0), float3(1.0));

    var coord_input = input;
    if (settings.snow_haze.z > 1.5) {
        coord_input = sqrt(input);
    }
    let coord = (coord_input * (COLOR_LUT_SIZE - 1.0) + float3(0.5)) / COLOR_LUT_SIZE;
    let graded = color_lut_texture.Sample(color_lut_sampler, coord).rgb;
    return lerp(color, graded * scale, strength);
}

uint pcg_hash(uint input) {
    let state = input * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

float grain_hash(uint2 cell, uint frame, uint salt) {
    let seed = cell.x * 1597334677u
        ^ cell.y * 3812015801u
        ^ frame * 2798796415u
        ^ salt;
    return float(pcg_hash(seed)) * (1.0 / 4294967295.0);
}

float3 film_grain(float3 color, float2 uv) {
    let strength = clamp(settings.grain.x, 0.0, 1.0);
    if (strength <= 0.001) {
        return color;
    }

    let viewport = max(settings.aa.yz, float2(1.0));
    let size = max(settings.grain.y, 0.5);
    let pixel = floor(uv * viewport / size);
    let cell = uint2(pixel);
    let coarse_cell = uint2(floor(pixel * 0.47));
    let film_frame = uint(floor(max(settings.grain.z, 0.0) * 24.0));

    let fine = grain_hash(cell, film_frame, 0x68bc21ebu) - 0.5;
    let coarse = grain_hash(coarse_cell, film_frame, 0x02e5be93u) - 0.5;
    let band = (fine - coarse * 0.58) * 1.28;

    let dye = grain_hash(cell, film_frame, 0x967a889bu) - 0.5;
    let grain_rgb = float3(
        band + dye * 0.075,
        band - dye * 0.035,
        band + dye * 0.095
    );

    let luma = clamp(luminance(color), 0.0, 1.0);
    let density = sqrt(max(1.0 - luma, 0.0));
    let highlight_rolloff = 1.0 - smoothstep(0.72, 0.985, luma);
    let black_guard = lerp(0.74, 1.0, smoothstep(0.01, 0.10, luma));
    let amount = strength * 0.18 * density * highlight_rolloff * black_guard;

    return max(color + grain_rgb * amount, float3(0.0));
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
bool valid_depth(float depth) {
    return depth > 0.0 && depth < 999999.0;
}
float3 world_ray(float2 uv) {

    let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var world_far = mul(ndc, settings.inv_view_proj);
    world_far = world_far / max(abs(world_far.w), 1e-6);
    return normalize(world_far.xyz - settings.camera_pos_time.xyz);
}

float3 cloud_world_ray(float2 uv) {
    let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 1.0, 1.0);
    var world_far = mul(ndc, settings.cloud_inv_view_proj);
    world_far = world_far / max(abs(world_far.w), 1e-6);
    return normalize(world_far.xyz - settings.camera_pos_time.xyz);
}

float3 world_position(float2 uv, float depth) {
    return settings.camera_pos_time.xyz + world_ray(uv) * depth;
}
float srgb_to_linear_channel(float c) {
    let value = select(settings.color.y > 2.0, max(c, 0.0), clamp(c, 0.0, 1.0));
    return select(value <= 0.04045, value / 12.92, pow((value + 0.055) / 1.055, 2.4));
}

float linear_to_srgb_channel(float c) {
    let value = max(c, 0.0);
    return select(value <= 0.0031308, 12.92 * value, 1.055 * pow(value, 1.0 / 2.4) - 0.055);
}

float3 srgb_to_linear(float3 color) {
    return float3(
        srgb_to_linear_channel(color.r),
        srgb_to_linear_channel(color.g),
        srgb_to_linear_channel(color.b)
    );
}

float3 linear_to_srgb(float3 color) {
    return float3(
        linear_to_srgb_channel(color.r),
        linear_to_srgb_channel(color.g),
        linear_to_srgb_channel(color.b)
    );
}

float openjk_fog_texel_alpha(float texel_x) {
    let x = clamp(texel_x, 0.0, 255.0);
    let table_index = floor(clamp(x / 32.0, 0.0, 1.0) * 255.0);
    let table_value = sqrt(table_index / 255.0);
    return floor(table_value * 255.0) / 255.0;
}

float openjk_global_fog_alpha(float forward_normalized) {

    let texel = max(forward_normalized, 0.0) * 32.0;
    let x0 = floor(texel);
    let frac_x = frac(texel);
    return lerp(
        openjk_fog_texel_alpha(x0),
        openjk_fog_texel_alpha(x0 + 1.0),
        frac_x
    );
}

uint policy_bits(int2 pixel) {
    let dims = djk_dimensions(reflection_policy_texture);
    let maximum = int2(int(dims.x) - 1, int(dims.y) - 1);
    let policy = djk_load(
        reflection_policy_texture,
        clamp(pixel, int2(0), maximum),
        0
    );
    return uint(round(clamp(policy.a, 0.0, 1.0) * 3.0));
}

bool ssr_receiver_at_pixel(int2 pixel) {
    let dims = djk_dimensions(reflection_policy_texture);
    let maximum = int2(int(dims.x) - 1, int(dims.y) - 1);
    return djk_load(reflection_policy_texture, clamp(pixel, int2(0), maximum), 0).r >= 0.5;
}

float legacy_global_fog_amount(float2 position) {
    let scale = abs(settings.taa_params.w);
    let depth_for_opaque = settings.legacy_fog.w;
    if (scale <= 0.0 || depth_for_opaque <= 0.001) {
        return 0.0;
    }
    let dims = djk_dimensions(linear_depth_texture);
    let pixel = clamp(
        int2(position),
        int2(0),
        int2(int(dims.x) - 1, int(dims.y) - 1)
    );
    let radial_depth = depth_at_pixel(pixel);

    if (!valid_depth(radial_depth) || (policy_bits(pixel) & 2u) == 0u) {
        return 0.0;
    }
    let uv = (float2(pixel) + float2(0.5)) / float2(float(dims.x), float(dims.y));
    let ray = world_ray(uv);
    let camera_forward = world_ray(float2(0.5));
    
    let forward_normalized = radial_depth * max(dot(ray, camera_forward), 0.0)
        / depth_for_opaque * scale;
    if (settings.taa_params.w < 0.0) {

        return clamp(1.0 - exp(-5.5412635 * forward_normalized * forward_normalized), 0.0, 1.0);
    }
    
    return openjk_global_fog_alpha(forward_normalized);
}

[shader("fragment")]
float4 fs_legacy_global_fog_encoded(VertexOut input) : SV_Target0 {
    let color = clamp(settings.legacy_fog.rgb, float3(0.0), float3(1.0));
    return float4(color, legacy_global_fog_amount(input.position.xy));
}

[shader("fragment")]
float4 fs_legacy_global_fog_linear(VertexOut input) : SV_Target0 {
    let color = srgb_to_linear(clamp(settings.legacy_fog.rgb, float3(0.0), float3(1.0)));
    return float4(color, legacy_global_fog_amount(input.position.xy));
}

float3 camera_motion_blur(float2 uv, float3 color, float depth) {
    let shutter_scale = max(settings.camera_fx.x, 0.0);
    if (shutter_scale <= 0.001 || !valid_depth(depth)) {
        return color;
    }

    let world = world_position(uv, depth);
    let prev_clip = mul(float4(world, 1.0), settings.motion_prev_view_proj);
    if (prev_clip.w <= 1e-5) {
        return color;
    }
    let prev_ndc = prev_clip.xy / prev_clip.w;
    let prev_uv = float2(prev_ndc.x * 0.5 + 0.5, 0.5 - prev_ndc.y * 0.5);
    if (any(prev_uv < float2(-0.10)) || any(prev_uv > float2(1.10))) {
        return color;
    }

    let viewport = max(settings.aa.yz, float2(1.0));
    var motion_px = (prev_uv - uv) * viewport * shutter_scale;
    let length_px = length(motion_px);
    if (length_px < 0.35) {
        return color;
    }
    motion_px *= min(1.0, 40.0 / max(length_px, 0.0001));
    let motion_uv = motion_px / viewport;

    let a = scene(uv - motion_uv * 0.50);
    let b = scene(uv - motion_uv * 0.25);
    let c = scene(uv + motion_uv * 0.25);
    let d = scene(uv + motion_uv * 0.50);
    return (a + d) * 0.12 + (b + c) * 0.23 + color * 0.30;
}

float dof_radius_px(float depth) {
    let strength = clamp(settings.camera_fx.y, 0.0, 1.0);
    if (strength <= 0.001 || !valid_depth(depth)) {
        return 0.0;
    }
    let focus = max(settings.camera_fx.z, 32.0);
    let relative_defocus = abs(depth - focus) / max(depth, 32.0);
    let max_radius = lerp(2.0, 14.0, strength);
    return smoothstep(0.015, 0.95, relative_defocus) * max_radius;
}

bool dof_use_high_quality(float radius) {
    let quality = settings.camera_fx.w;
    return quality > 1.5 || (quality > 0.5 && radius >= 6.0);
}

float3 depth_of_field(float2 uv, float3 color, float depth) {
    let radius = dof_radius_px(depth);
    if (radius < 0.20) {
        return color;
    }

    let texel_y = 1.0 / max(settings.aa.z, 1.0);
    
    let horizontal = dof_horizontal_texture.Sample(scene_sampler, uv);
    if (horizontal.a < 0.5) {
        return color;
    }
    let center = horizontal.rgb;
    var blurred : float3 = float3(0.0);
    if (dof_use_high_quality(radius)) {
        let scale = radius / 7.30294072;
        let o1 = 1.45842952 * scale * texel_y;
        let o2 = 3.40398481 * scale * texel_y;
        let o3 = 5.35180578 * scale * texel_y;
        let o4 = 7.30294072 * scale * texel_y;
        blurred = center * 0.13357122;
        blurred += (dof_horizontal_texture.Sample(scene_sampler, uv + float2(0.0, o1)).rgb + dof_horizontal_texture.Sample(scene_sampler, uv - float2(0.0, o1)).rgb) * 0.23330843;
        blurred += (dof_horizontal_texture.Sample(scene_sampler, uv + float2(0.0, o2)).rgb + dof_horizontal_texture.Sample(scene_sampler, uv - float2(0.0, o2)).rgb) * 0.13592781;
        blurred += (dof_horizontal_texture.Sample(scene_sampler, uv + float2(0.0, o3)).rgb + dof_horizontal_texture.Sample(scene_sampler, uv - float2(0.0, o3)).rgb) * 0.05138318;
        blurred += (dof_horizontal_texture.Sample(scene_sampler, uv + float2(0.0, o4)).rgb + dof_horizontal_texture.Sample(scene_sampler, uv - float2(0.0, o4)).rgb) * 0.01259497;
    } else {
        let scale = radius / 3.23076923;
        let o1 = 1.38461538 * scale * texel_y;
        let o2 = 3.23076923 * scale * texel_y;
        blurred = center * 0.22702703;
        blurred += (dof_horizontal_texture.Sample(scene_sampler, uv + float2(0.0, o1)).rgb + dof_horizontal_texture.Sample(scene_sampler, uv - float2(0.0, o1)).rgb) * 0.31621622;
        blurred += (dof_horizontal_texture.Sample(scene_sampler, uv + float2(0.0, o2)).rgb + dof_horizontal_texture.Sample(scene_sampler, uv - float2(0.0, o2)).rgb) * 0.07027027;
    }
    return lerp(color, blurred, smoothstep(0.20, 1.25, radius));
}

float3 project_uv(float3 world) {
    let clip = mul(float4(world, 1.0), settings.view_proj);
    if (clip.w <= 1e-5) {
        return float3(-10.0, -10.0, -1.0);
    }
    let ndc = clip.xyz / clip.w;
    return float3(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, ndc.z);
}
float3 surface_normal(int2 pixel) {
    let dims = djk_dimensions(linear_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let d0 = depth_at_pixel(pixel);
    if (!valid_depth(d0)) {
        return float3(0.0, 1.0, 0.0);
    }
    let uv0 = (float2(pixel) + float2(0.5)) / dims_f;
    let px = pixel + int2(1, 0);
    let py = pixel + int2(0, 1);
    let dx_depth = depth_at_pixel(px);
    let dy_depth = depth_at_pixel(py);
    if (!valid_depth(dx_depth) || !valid_depth(dy_depth)) {
        return normalize(-world_ray(uv0));
    }
    let uvx = (float2(px) + float2(0.5)) / dims_f;
    let uvy = (float2(py) + float2(0.5)) / dims_f;

    let r0 = world_ray(uv0) * d0;
    let r1 = world_ray(uvx) * dx_depth;
    let r2 = world_ray(uvy) * dy_depth;
    var n = normalize(cross(r1 - r0, r2 - r0));
    if (dot(n, -r0) < 0.0) {
        n = -n;
    }
    return n;
}

static const float TAA_DEFAULT_HISTORY_BLEND_RATE = 0.1;
static const float TAA_MIN_HISTORY_BLEND_RATE = 0.015;

float taa_rcp(float x) {
    return 1.0 / x;
}

float taa_max3(float3 x) {
    return max(x.r, max(x.g, x.b));
}

float3 taa_tonemap(float3 color) {
    return color * taa_rcp(taa_max3(color) + 1.0);
}

float3 taa_reverse_tonemap(float3 color) {
    return color * taa_rcp(1.0 - taa_max3(color));
}

float3 taa_rgb_to_ycocg(float3 rgb) {
    let y = (rgb.r / 4.0) + (rgb.g / 2.0) + (rgb.b / 4.0);
    let co = (rgb.r / 2.0) - (rgb.b / 2.0);
    let cg = (-rgb.r / 4.0) + (rgb.g / 2.0) - (rgb.b / 4.0);
    return float3(y, co, cg);
}

float3 taa_ycocg_to_rgb(float3 ycocg) {
    let r = ycocg.x + ycocg.y - ycocg.z;
    let g = ycocg.x + ycocg.z;
    let b = ycocg.x - ycocg.y - ycocg.z;
    return clamp(float3(r, g, b), float3(0.0), float3(1.0));
}

float3 taa_clip_towards_aabb_center(float3 history_color, float3 current_color, float3 aabb_min, float3 aabb_max) {
    let p_clip = 0.5 * (aabb_max + aabb_min);
    let e_clip = 0.5 * (aabb_max - aabb_min) + float3(0.00000001);
    let v_clip = history_color - p_clip;
    let v_unit = v_clip / e_clip;
    let a_unit = abs(v_unit);
    let ma_unit = taa_max3(a_unit);
    if (ma_unit > 1.0) {
        return p_clip + (v_clip / ma_unit);
    }
    return history_color;
}

int2 taa_pixel_from_uv(float2 uv, uint2 dims) {
    let p = int2(float2(dims) * clamp(uv, float2(0.0), float2(0.99999994)));
    return clamp(p, int2(0), int2(dims) - int2(1));
}

float3 taa_sample_current_nearest(float2 uv) {
    let dims = djk_dimensions(scene_texture);
    var djk_sample = djk_load(scene_texture, taa_pixel_from_uv(uv, dims), 0).rgb;
    if (settings.taa_params.x > 0.5) {
        djk_sample = taa_tonemap(djk_sample);
    }
    return taa_rgb_to_ycocg(djk_sample);
}

float3 taa_sample_history_linear(float u, float v) {
    return history_texture.Sample(scene_sampler, float2(u, v)).rgb;
}

float taa_depth_nearest(float2 uv) {
    let dims = djk_dimensions(taa_depth);
    return djk_load(taa_depth, taa_pixel_from_uv(uv, dims), 0);
}

float2 taa_motion_nearest(float2 uv) {
    let dims = djk_dimensions(taa_motion_vectors);
    return djk_load(taa_motion_vectors, taa_pixel_from_uv(uv, dims), 0).rg;
}

float taa_history_confidence_nearest(float2 uv) {
    let dims = djk_dimensions(history_texture);
    return djk_load(history_texture, taa_pixel_from_uv(uv, dims), 0).a;
}

struct TaaResolve {
    float3 color;
    float history_confidence;
};

#if DJK_RT_REGIONAL
TaaResolve taa_resolve_bevy(float2 uv) { return rt_taa_resolve(uv); }
#else
TaaResolve taa_resolve_bevy(float2 uv) {
    let texture_size = float2(djk_dimensions(scene_texture));
    let texel_size = 1.0 / texture_size;
    var current_color = djk_load(
        scene_texture,
        taa_pixel_from_uv(uv, djk_dimensions(scene_texture)),
        0
    ).rgb;
    if (settings.taa_params.x > 0.5) {
        current_color = taa_tonemap(current_color);
    }

    var djk_out : TaaResolve = {};

    if (any(abs(taa_motion_nearest(uv)) > float2(1.0))) {
        return TaaResolve(current_color, 1.0);
    }

    if (settings.scene.w <= 0.5) {
        djk_out.color = current_color;
        djk_out.history_confidence = 1.0 / TAA_MIN_HISTORY_BLEND_RATE;
        return djk_out;
    }

    let offset = texel_size * 2.0;
    let d_uv_tl = uv + float2(-offset.x, offset.y);
    let d_uv_tr = uv + float2( offset.x, offset.y);
    let d_uv_bl = uv + float2(-offset.x,-offset.y);
    let d_uv_br = uv + float2( offset.x,-offset.y);
    var closest_uv = uv;
    let d_tl = taa_depth_nearest(d_uv_tl);
    let d_tr = taa_depth_nearest(d_uv_tr);
    var closest_depth = taa_depth_nearest(uv);
    let d_bl = taa_depth_nearest(d_uv_bl);
    let d_br = taa_depth_nearest(d_uv_br);
    if (d_tl > closest_depth) {
        closest_uv = d_uv_tl;
        closest_depth = d_tl;
    }
    if (d_tr > closest_depth) {
        closest_uv = d_uv_tr;
        closest_depth = d_tr;
    }
    if (d_bl > closest_depth) {
        closest_uv = d_uv_bl;
        closest_depth = d_bl;
    }
    if (d_br > closest_depth) {
        closest_uv = d_uv_br;
    }
    let closest_motion_vector = taa_motion_nearest(closest_uv);
    let history_uv = uv - closest_motion_vector;

    let sample_position = history_uv * texture_size;
    let texel_center = floor(sample_position - 0.5) + 0.5;
    let f = sample_position - texel_center;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let texel_position_0 = (texel_center - 1.0) * texel_size;
    let texel_position_3 = (texel_center + 2.0) * texel_size;
    let texel_position_12 = (texel_center + (w2 / w12)) * texel_size;
    var history_color = taa_sample_history_linear(texel_position_12.x, texel_position_0.y) * w12.x * w0.y;
    history_color += taa_sample_history_linear(texel_position_0.x, texel_position_12.y) * w0.x * w12.y;
    history_color += taa_sample_history_linear(texel_position_12.x, texel_position_12.y) * w12.x * w12.y;
    history_color += taa_sample_history_linear(texel_position_3.x, texel_position_12.y) * w3.x * w12.y;
    history_color += taa_sample_history_linear(texel_position_12.x, texel_position_3.y) * w12.x * w3.y;

    let s_tl = taa_sample_current_nearest(uv + float2(-texel_size.x,  texel_size.y));
    let s_tm = taa_sample_current_nearest(uv + float2( 0.0,           texel_size.y));
    let s_tr = taa_sample_current_nearest(uv + float2( texel_size.x,  texel_size.y));
    let s_ml = taa_sample_current_nearest(uv + float2(-texel_size.x,  0.0));
    let s_mm = taa_rgb_to_ycocg(current_color);
    let s_mr = taa_sample_current_nearest(uv + float2( texel_size.x,  0.0));
    let s_bl = taa_sample_current_nearest(uv + float2(-texel_size.x, -texel_size.y));
    let s_bm = taa_sample_current_nearest(uv + float2( 0.0,          -texel_size.y));
    let s_br = taa_sample_current_nearest(uv + float2( texel_size.x, -texel_size.y));
    let moment_1 = s_tl + s_tm + s_tr + s_ml + s_mm + s_mr + s_bl + s_bm + s_br;
    let moment_2 = (s_tl * s_tl) + (s_tm * s_tm) + (s_tr * s_tr) +
        (s_ml * s_ml) + (s_mm * s_mm) + (s_mr * s_mr) +
        (s_bl * s_bl) + (s_bm * s_bm) + (s_br * s_br);
    let mean = moment_1 / 9.0;
    let variance = (moment_2 / 9.0) - (mean * mean);
    let std_deviation = sqrt(max(variance, float3(0.0)));
    history_color = taa_rgb_to_ycocg(history_color);
    history_color = taa_clip_towards_aabb_center(
        history_color,
        s_mm,
        mean - std_deviation,
        mean + std_deviation
    );
    history_color = taa_ycocg_to_rgb(history_color);

    var history_confidence = taa_history_confidence_nearest(uv);
    let pixel_motion_vector = abs(closest_motion_vector) * texture_size;
    if (pixel_motion_vector.x < 0.01 && pixel_motion_vector.y < 0.01) {
        history_confidence += 10.0;
    } else {
        history_confidence = 1.0;
    }

    var current_color_factor = clamp(
        1.0 / history_confidence,
        TAA_MIN_HISTORY_BLEND_RATE,
        TAA_DEFAULT_HISTORY_BLEND_RATE
    );

    if (any(clamp(history_uv, float2(0.0), float2(1.0)) != history_uv)) {
        current_color_factor = 1.0;
        history_confidence = 1.0;
    }

    current_color = lerp(history_color, current_color, current_color_factor);
    djk_out.color = current_color;
    djk_out.history_confidence = history_confidence;
    return djk_out;
}
#endif

float3 taa_display_color(float3 color) {
    if (settings.taa_params.x > 0.5) {
        return taa_reverse_tonemap(color);
    }
    return color;
}

float3 fxaa_color(float2 uv, float2 texel) {

    let rgb_m = scene(uv);
    let rgb_nw = scene(uv + texel * float2(-1.0, -1.0));
    let rgb_ne = scene(uv + texel * float2( 1.0, -1.0));
    let rgb_sw = scene(uv + texel * float2(-1.0,  1.0));
    let rgb_se = scene(uv + texel * float2( 1.0,  1.0));

    let luma_m = luminance(rgb_m);
    let luma_nw = luminance(rgb_nw);
    let luma_ne = luminance(rgb_ne);
    let luma_sw = luminance(rgb_sw);
    let luma_se = luminance(rgb_se);
    let luma_min = min(luma_m, min(min(luma_nw, luma_ne), min(luma_sw, luma_se)));
    let luma_max = max(luma_m, max(max(luma_nw, luma_ne), max(luma_sw, luma_se)));
    if (luma_max - luma_min < max(0.0312, luma_max * 0.125)) {
        return rgb_m;
    }

    var dir = float2(
        -((luma_nw + luma_ne) - (luma_sw + luma_se)),
         ((luma_nw + luma_sw) - (luma_ne + luma_se))
    );
    let reduce = max(
        (luma_nw + luma_ne + luma_sw + luma_se) * (0.25 * 0.125),
        1.0 / 128.0
    );
    let reciprocal_min = 1.0 / (min(abs(dir.x), abs(dir.y)) + reduce);
    dir = clamp(dir * reciprocal_min, float2(-8.0), float2(8.0)) * texel;

    let rgb_a = 0.5 * (
        scene(uv + dir * (1.0 / 3.0 - 0.5)) +
        scene(uv + dir * (2.0 / 3.0 - 0.5))
    );
    let rgb_b = rgb_a * 0.5 + 0.25 * (
        scene(uv + dir * -0.5) +
        scene(uv + dir * 0.5)
    );
    let luma_b = luminance(rgb_b);
    if (luma_b < luma_min || luma_b > luma_max) {
        return rgb_a;
    }
    return rgb_b;
}

struct BloomLevels {
    float3 djk_half;
    float3 quarter;
    float3 eighth;
    float halation_half;
    float halation_quarter;
};

BloomLevels bloom_levels(float2 uv) {
    var levels : BloomLevels = {};
    let djk_half = bloom_half_texture.Sample(scene_sampler, uv);
    let quarter = bloom_quarter_texture.Sample(scene_sampler, uv);
    levels.djk_half = djk_half.rgb;
    levels.quarter = quarter.rgb;
    levels.eighth = bloom_eighth_texture.Sample(scene_sampler, uv).rgb;
    levels.halation_half = djk_half.a;
    levels.halation_quarter = quarter.a;
    return levels;
}

float3 bloom_color(BloomLevels levels) {

    return levels.djk_half * 0.18 + levels.quarter * 0.28 + levels.eighth * 0.54;
}

float halation_red_levels(BloomLevels levels) {

    return levels.halation_half * 0.72 + levels.halation_quarter * 0.28;
}

float halation_red(float2 uv) {
    let djk_half = bloom_half_texture.Sample(scene_sampler, uv).a;
    let quarter = bloom_quarter_texture.Sample(scene_sampler, uv).a;
    return djk_half * 0.72 + quarter * 0.28;
}

float3 apply_film_halation(float3 color, float red_return) {

    let source_luma = luminance(color);
    let core_suppression = 1.0 - smoothstep(0.72, 1.20, source_luma) * 0.52;
    let halo = red_return * core_suppression;
    return color + float3(halo, halo * 0.11, halo * 0.018) * 0.40;
}

float2 ssao_bilateral_tap(int2 history_pixel, float bilinear_weight, float centre_depth) {
    let dims = djk_dimensions(ssao_history_texture);
    let max_pixel = int2(int(dims.x) - 1, int(dims.y) - 1);
    let sample_value = djk_load(
        ssao_history_texture,
        clamp(history_pixel, int2(0), max_pixel),
        0
    );
    if (!valid_depth(sample_value.g)) {
        return float2(0.0, 0.0);
    }

    let depth_range = max(16.0, centre_depth * 0.025);
    let relative_delta = abs(sample_value.g - centre_depth) / depth_range;
    var depth_weight = max(1.0 - relative_delta, 0.0);
    depth_weight *= depth_weight;
    let weight = bilinear_weight * depth_weight;
    return float2(sample_value.r * weight, weight);
}

float ssao_factor(int2 pixel, float centre_depth) {
    if (!valid_depth(centre_depth)) {
        return 1.0;
    }

    let full_viewport = max(settings.aa.yz, float2(1.0));
    let uv = (float2(pixel) + float2(0.5)) / full_viewport;
    let history_dims_u = djk_dimensions(ssao_history_texture);

    if (all(history_dims_u == uint2(uint(full_viewport.x), uint(full_viewport.y)))) {
        let sample_value = djk_load(ssao_history_texture, pixel, 0);
        if (!valid_depth(sample_value.g)) {
            return 1.0;
        }
        return clamp(sample_value.r, 0.0, 1.0);
    }
    let history_dims = float2(float(history_dims_u.x), float(history_dims_u.y));
    let history_coord = uv * history_dims - float2(0.5);
    let base = int2(floor(history_coord));
    let f = frac(history_coord);

    let w00 = (1.0 - f.x) * (1.0 - f.y);
    let w10 = f.x * (1.0 - f.y);
    let w01 = (1.0 - f.x) * f.y;
    let w11 = f.x * f.y;

    let a = ssao_bilateral_tap(base, w00, centre_depth);
    let b = ssao_bilateral_tap(base + int2(1, 0), w10, centre_depth);
    let c = ssao_bilateral_tap(base + int2(0, 1), w01, centre_depth);
    let d = ssao_bilateral_tap(base + int2(1, 1), w11, centre_depth);
    let accumulated = a + b + c + d;
    if (accumulated.y <= 1e-5) {
        return 1.0;
    }
    return clamp(accumulated.x / accumulated.y, 0.0, 1.0);
}

static const int CONTACT_SHADOW_STEPS = 16;

static const float CONTACT_SHADOW_LENGTH = 10.0; 
static const float CONTACT_SHADOW_THICKNESS = 3.2;

static const float CONTACT_SHADOW_MIN_HEIGHT = 1.5;
static const float CONTACT_SHADOW_STRENGTH = 0.5; 

float contact_shadow_noise(int2 pixel) {
    return frac(52.9829189 * frac(dot(float2(pixel), float2(0.06711056, 0.00583715))));
}

float3 contact_shadow_normal(int2 pixel, float3 p0, float d0) {
    let dims = djk_dimensions(linear_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let dl = depth_at_pixel(pixel + int2(-1, 0));
    let dr = depth_at_pixel(pixel + int2(1, 0));
    let du = depth_at_pixel(pixel + int2(0, -1));
    let dd = depth_at_pixel(pixel + int2(0, 1));
    let ok_l = valid_depth(dl);
    let ok_r = valid_depth(dr);
    let ok_u = valid_depth(du);
    let ok_d = valid_depth(dd);
    if (!(ok_l || ok_r) || !(ok_u || ok_d)) {
        return normalize(settings.camera_pos_time.xyz - p0);
    }
    let use_left = ok_l && (!ok_r || abs(dl - d0) < abs(dr - d0));
    let use_up = ok_u && (!ok_d || abs(du - d0) < abs(dd - d0));
    let px = select(bool2(use_left), pixel + int2(-1, 0), pixel + int2(1, 0));
    let py = select(bool2(use_up), pixel + int2(0, -1), pixel + int2(0, 1));

    let r0 = world_ray((float2(pixel) + float2(0.5)) / dims_f) * d0;
    let rel_x = world_ray((float2(px) + float2(0.5)) / dims_f) * select(use_left, dl, dr);
    let rel_y = world_ray((float2(py) + float2(0.5)) / dims_f) * select(use_up, du, dd);
    let tx = select(bool3(use_left), r0 - rel_x, rel_x - r0);
    let ty = select(bool3(use_up), r0 - rel_y, rel_y - r0);
    var n = normalize(cross(tx, ty));
    if (dot(n, -r0) < 0.0) {
        n = -n;
    }
    return n;
}

static float contact_shadow_reason = 0.0;

float3 contact_shadow_debug_color(float factor) {
    let r = contact_shadow_reason;
    if (r > 3.5) { return float3(1.0, 0.0, 0.0); }
    if (r > 2.5) { return float3(1.0, 1.0, 0.0); }
    if (r > 1.5) { return float3(0.0, 0.2, 1.0); }
    if (r > 0.5) { return float3(1.0, 0.0, 1.0); }
    return float3(factor);
}

float contact_shadow_factor(int2 pixel, float3 world, float centre_depth) {
    contact_shadow_reason = 0.0;
    if (settings.scene.x <= 0.5 || !valid_depth(centre_depth)) {
        contact_shadow_reason = 1.0;
        return 1.0;
    }
    let camera = settings.camera_pos_time.xyz;
    
    let toward_sun = -normalize(settings.cloud_sun_direction.xyz);
    let n = contact_shadow_normal(pixel, world, centre_depth);

    let facing = smoothstep(0.02, 0.30, dot(n, toward_sun));
    if (facing <= 0.0) {
        contact_shadow_reason = 2.0;
        return 1.0;
    }

    let p0 = world + n * (1.0 + centre_depth * 0.001);
    var p1 = p0 + toward_sun * CONTACT_SHADOW_LENGTH;
    let c0 = mul(float4(p0, 1.0), settings.view_proj);
    if (c0.w <= 1.0) {
        contact_shadow_reason = 3.0;
        return 1.0;
    }
    var c1 = mul(float4(p1, 1.0), settings.view_proj);
    if (c1.w < 1.0) {
        p1 = lerp(p0, p1, (c0.w - 1.0) / (c0.w - c1.w));
        c1 = mul(float4(p1, 1.0), settings.view_proj);
    }
    let ndc0 = c0.xy / c0.w;
    let ndc1 = c1.xy / c1.w;
    let inv_w0 = 1.0 / c0.w;
    let inv_w1 = 1.0 / max(c1.w, 1.0e-3);

    let delta = ndc1 - ndc0;
    let safe_delta = select(abs(delta) < float2(1.0e-6), float2(1.0e-6), delta);
    let edge = select(safe_delta > float2(0.0), float2(1.0), float2(-1.0));
    let to_edge = (edge - ndc0) / safe_delta;
    let s_end = clamp(min(to_edge.x, to_edge.y), 0.0, 1.0);

    let dims = djk_dimensions(linear_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let length_px = length(delta * 0.5 * dims_f) * s_end;
    if (length_px < 2.0) {
        contact_shadow_reason = 4.0;
        return 1.0; 
    }
    let steps = clamp(int(length_px), 2, CONTACT_SHADOW_STEPS);
    let step_s = s_end / float(steps);

    let a0 = p0 * inv_w0;
    let a1 = p1 * inv_w1;
    
    let thickness = CONTACT_SHADOW_THICKNESS + centre_depth * 0.015;
    let min_height = CONTACT_SHADOW_MIN_HEIGHT + centre_depth * 0.004;
    let jitter = 0.25 + 0.75 * contact_shadow_noise(pixel);

    var amount = 0.0;
    for (var i : int = 0; i < steps; i = i + 1) {
        let s = (float(i) + jitter) * step_s;
        let ndc = lerp(ndc0, ndc1, s);
        let uv = float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        let surface = depth_at_uv(uv);
        if (!valid_depth(surface)) {
            continue; 
        }
        let ray_world = lerp(a0, a1, s) / lerp(inv_w0, inv_w1, s);
        let to_ray = ray_world - camera;
        let ray_depth = length(to_ray);
        let penetration = ray_depth - surface;
        if (penetration <= 0.0 || penetration >= thickness) {
            continue; 
        }

        let sample_world = camera + world_ray(uv) * surface;
        if (dot(n, sample_world - world) < min_height) {
            continue;
        }
        
        let visibility = clamp((penetration / thickness - 0.5) * 2.0, 0.0, 1.0);
        
        let along = clamp(distance(ray_world, p0) / CONTACT_SHADOW_LENGTH, 0.0, 1.0);
        amount = (1.0 - visibility) * (1.0 - smoothstep(0.55, 1.0, along));
        break;
    }
    return 1.0 - amount * facing * CONTACT_SHADOW_STRENGTH;
}

float post_puddle_amount(float3 world, float normal_y) {
    let accumulation = clamp(settings.rain.w, 0.0, 1.0);
    if (accumulation <= 0.001 || normal_y < 0.75
        || settings.rain_occlusion.z <= 0.0 || settings.rain_occlusion.w <= 0.0) {
        return 0.0;
    }
    let field = weather_sample_field(
        rain_occlusion_height,
        world,
        settings.rain_occlusion.xy,
        settings.rain_occlusion.zw,
        normal_y
    );
    if (field.exposure <= 0.001) {
        return 0.0;
    }
    let shape = weather_puddle_shape(field, world.xz, accumulation, settings.weather_look.x);
    return shape.coverage * field.exposure * smoothstep(0.75, 0.95, normal_y);
}

float3 finalize_puddle_film(float3 color, float3 world, float puddle) {
    let water = smoothstep(0.04, 0.78, puddle);
    if (water <= 0.001) {
        return color;
    }

    let luma = luminance(color);
    let saturated = max(lerp(float3(luma), color, 1.045), float3(0.0));
    let clear_wet = saturated * 0.80;
    let view_dir = normalize(settings.camera_pos_time.xyz - world);
    let grazing = 1.0 - clamp(abs(view_dir.y), 0.0, 1.0);
    let film_strength = min(water * lerp(0.48, 0.30, grazing) * 2.0, 1.0);
    return lerp(color, clear_wet, film_strength);
}

float resolved_scene_radial_depth(int2 pixel) {
    let dims = djk_dimensions(ssr_visibility_texture);
    let maximum = int2(int(dims.x) - 1, int(dims.y) - 1);
    let clamped_pixel = clamp(pixel, int2(0), maximum);
    let device_depth = djk_load(ssr_visibility_texture, clamped_pixel, 0).x;
    if (device_depth <= 0.0) {
        return 1.0e30;
    }

    let dims_f = float2(float(dims.x), float(dims.y));
    let uv = (float2(clamped_pixel) + float2(0.5)) / dims_f;
    let ndc = float4(
        uv.x * 2.0 - 1.0,
        1.0 - uv.y * 2.0,
        device_depth,
        1.0
    );
    var world = mul(ndc, settings.inv_view_proj);
    if (abs(world.w) <= 1.0e-6) {
        return 1.0e30;
    }
    world = world / world.w;
    return distance(world.xyz, settings.camera_pos_time.xyz);
}

bool bsp_frontmost_at_pixel(int2 pixel) {
    let bsp_depth = depth_at_pixel(pixel);
    if (!valid_depth(bsp_depth)) {
        return false;
    }
    let scene_depth = resolved_scene_radial_depth(pixel);
    if (!valid_depth(scene_depth)) {
        return false;
    }

    let tolerance = max(2.0, bsp_depth * 0.002);
    return scene_depth + tolerance >= bsp_depth;
}

struct SsrBilateralTap {
    float4 value;
    float weight;
};SsrBilateralTap ssr_bilateral_tap(int2 history_pixel, float bilinear_weight, float centre_depth) {
    let dims = djk_dimensions(ssr_history_texture);
    let max_pixel = int2(int(dims.x) - 1, int(dims.y) - 1);
    let pixel = clamp(history_pixel, int2(0), max_pixel);
    let reflection = djk_load(ssr_history_texture, pixel, 0);
    let sample_depth = djk_load(ssr_depth_texture, pixel, 0).x;

    var result : SsrBilateralTap = {};
    result.value = float4(0.0);
    result.weight = 0.0;
    if (!valid_depth(sample_depth)) {
        return result;
    }

    let depth_range = max(18.0, centre_depth * 0.025);
    let relative_delta = abs(sample_depth - centre_depth) / depth_range;
    var depth_weight = max(1.0 - relative_delta, 0.0);
    depth_weight *= depth_weight;
    result.weight = bilinear_weight * depth_weight;
    result.value = reflection * result.weight;
    return result;
}

static const float SSR_ADDITIVE_SHARE = 0.55;

uint ssr_debug_mode() {
    let mode = uint(max(settings.scene.z - 1.0, 0.0) + 0.5);

    if (mode == 6u || mode == 8u || mode > 9u) {
        return 0u;
    }
    return mode;
}

float2 ssr_history_coord(int2 pixel) {
    let full_viewport = max(settings.aa.yz, float2(1.0));
    let uv = (float2(pixel) + float2(0.5)) / full_viewport;
    let history_dims_u = djk_dimensions(ssr_history_texture);
    return uv * float2(float(history_dims_u.x), float(history_dims_u.y)) - float2(0.5);
}

float4 ssr_raw_history(int2 pixel) {
    let dims = djk_dimensions(ssr_history_texture);
    let maximum = int2(int(dims.x) - 1, int(dims.y) - 1);
    let coord = int2(round(ssr_history_coord(pixel)));
    return djk_load(ssr_history_texture, clamp(coord, int2(0), maximum), 0);
}

float3 temporal_ssr_color(int2 pixel, float centre_depth, float3 color, float puddle) {
    let debug_mode = ssr_debug_mode();

    let miss = select(bool3(debug_mode != 0u), float3(0.0), color);
    if (settings.scene.z <= 0.5 || !valid_depth(centre_depth)) {
        return miss;
    }

    if (debug_mode == 3u || debug_mode == 7u || debug_mode == 9u) {
        return max(ssr_raw_history(pixel).rgb, float3(0.0));
    }
    if (debug_mode == 5u) {

        let dims = djk_dimensions(ssr_depth_texture);
        let maximum = int2(int(dims.x) - 1, int(dims.y) - 1);
        let coord = clamp(int2(round(ssr_history_coord(pixel))), int2(0), maximum);
        let stored = djk_load(ssr_depth_texture, coord, 0).x;
        if (stored <= 0.0) {
            return float3(1.0, 0.0, 0.0);
        }

        return float3(0.0, 1.0, 0.0);
    }
    if (debug_mode == 4u) {

        if (!ssr_receiver_at_pixel(pixel)) {
            return float3(1.0, 0.0, 0.0);
        }
        if (!bsp_frontmost_at_pixel(pixel)) {
            return float3(0.0, 0.0, 1.0);
        }
        return float3(0.0, 1.0, 0.0);
    }

    if (!ssr_receiver_at_pixel(pixel) || !bsp_frontmost_at_pixel(pixel)) {
        return miss;
    }

    let full_viewport = max(settings.aa.yz, float2(1.0));
    let uv = (float2(pixel) + float2(0.5)) / full_viewport;
    let history_dims_u = djk_dimensions(ssr_history_texture);
    let history_dims = float2(float(history_dims_u.x), float(history_dims_u.y));
    let history_coord = uv * history_dims - float2(0.5);
    let base = int2(floor(history_coord));
    let f = frac(history_coord);

    let taps : SsrBilateralTap[4] = {ssr_bilateral_tap(base, (1.0 - f.x) * (1.0 - f.y), centre_depth),
        ssr_bilateral_tap(base + int2(1, 0), f.x * (1.0 - f.y), centre_depth),
        ssr_bilateral_tap(base + int2(0, 1), (1.0 - f.x) * f.y, centre_depth),
        ssr_bilateral_tap(base + int2(1, 1), f.x * f.y, centre_depth)};

    var accumulated = float4(0.0);
    var total_weight = 0.0;
    for (var i = 0u; i < 4u; i = i + 1u) {
        accumulated += taps[i].value;
        total_weight += taps[i].weight;
    }
    if (total_weight <= 1e-5) {
        return miss;
    }

    let resolved = accumulated / total_weight;
    let water = smoothstep(0.04, 0.78, puddle);
    let reflection_weight = clamp(resolved.a, 0.0, lerp(0.60, 0.94, water));
    if (debug_mode == 1u) {
        return max(resolved.rgb, float3(0.0));
    }
    if (debug_mode == 2u) {
        return float3(reflection_weight);
    }

    return color + max(resolved.rgb, float3(0.0))
        * (reflection_weight * SSR_ADDITIVE_SHARE);
}

float3 reflection_debug_color(int2 pixel, float centre_depth, float3 _base) {
    if (!valid_depth(centre_depth) || !bsp_frontmost_at_pixel(pixel)) {
        return float3(0.0);
    }

    let dims_u = djk_dimensions(reflection_policy_texture);
    let maximum = int2(int(dims_u.x) - 1, int(dims_u.y) - 1);
    let policy = djk_load(
        reflection_policy_texture,
        clamp(pixel, int2(0), maximum),
        0
    );
    let quality = uint(settings.taa_params.z + 0.5);

    if (quality >= 3u && policy.g >= 0.5) {
        return float3(1.0, 0.05, 0.85);
    }

    if (quality >= 2u && policy.r >= 0.5 && settings.scene.z > 0.5) {
        let full_viewport = max(settings.aa.yz, float2(1.0));
        let uv = (float2(pixel) + float2(0.5)) / full_viewport;
        let history_dims_u = djk_dimensions(ssr_history_texture);
        let history_dims = float2(float(history_dims_u.x), float(history_dims_u.y));
        let history_coord = uv * history_dims - float2(0.5);
        let base_pixel = int2(floor(history_coord));
        let f = frac(history_coord);
        let taps : SsrBilateralTap[4] = {ssr_bilateral_tap(base_pixel, (1.0 - f.x) * (1.0 - f.y), centre_depth),
            ssr_bilateral_tap(base_pixel + int2(1, 0), f.x * (1.0 - f.y), centre_depth),
            ssr_bilateral_tap(base_pixel + int2(0, 1), (1.0 - f.x) * f.y, centre_depth),
            ssr_bilateral_tap(base_pixel + int2(1, 1), f.x * f.y, centre_depth)};
        var accumulated_alpha = 0.0;
        var total_weight = 0.0;
        for (var i = 0u; i < 4u; i = i + 1u) {
            accumulated_alpha += taps[i].value.a;
            total_weight += taps[i].weight;
        }
        if (total_weight > 1e-5 && accumulated_alpha / total_weight > 0.01) {
            return float3(0.05, 1.0, 0.18);
        }
    }

    let packed_policy_bits = uint(round(clamp(policy.a, 0.0, 1.0) * 3.0));
    if (quality >= 1u && (packed_policy_bits & 1u) != 0u) {
        return float3(0.06, 0.20, 1.0);
    }
    if (quality >= 2u && policy.r >= 0.5) {
        return float3(0.18, 0.18, 0.18);
    }
    return float3(0.0);
}

float4 froxel_value(uint x, uint y, uint z) {
    let cx = min(x, FROXEL_X - 1u);
    let cy = min(y, FROXEL_Y - 1u);
    let cz = min(z, FROXEL_Z - 1u);
    let index = cz * FROXEL_X * FROXEL_Y + cy * FROXEL_X + cx;
    return integrated_fog[index];
}

float4 sample_integrated_fog(float2 uv, float depth) {
    let fx = clamp(uv.x, 0.0, 0.999999) * float(FROXEL_X - 1u);
    let fy = clamp(uv.y, 0.0, 0.999999) * float(FROXEL_Y - 1u);
    let normalized_z = clamp(
        log(max(depth, FROXEL_NEAR) / FROXEL_NEAR) / log(FROXEL_FAR / FROXEL_NEAR),
        0.0,
        1.0
    );
    let fz = clamp(
        normalized_z * float(FROXEL_Z) - 1.0,
        0.0,
        float(FROXEL_Z - 1u)
    );

    let x0 = uint(floor(fx));
    let y0 = uint(floor(fy));
    let z0 = uint(floor(fz));
    let x1 = min(x0 + 1u, FROXEL_X - 1u);
    let y1 = min(y0 + 1u, FROXEL_Y - 1u);
    let z1 = min(z0 + 1u, FROXEL_Z - 1u);
    let tx = frac(fx);
    let ty = frac(fy);
    let tz = frac(fz);

    let c000 = froxel_value(x0, y0, z0);
    let c100 = froxel_value(x1, y0, z0);
    let c010 = froxel_value(x0, y1, z0);
    let c110 = froxel_value(x1, y1, z0);
    let c001 = froxel_value(x0, y0, z1);
    let c101 = froxel_value(x1, y0, z1);
    let c011 = froxel_value(x0, y1, z1);
    let c111 = froxel_value(x1, y1, z1);
    let c00 = lerp(c000, c100, tx);
    let c10 = lerp(c010, c110, tx);
    let c01 = lerp(c001, c101, tx);
    let c11 = lerp(c011, c111, tx);
    let c0 = lerp(c00, c10, ty);
    let c1 = lerp(c01, c11, ty);
    return lerp(c0, c1, tz);
}

static const float CLOUD_WEATHER_TILE_CUMULUS = 13333.0;
static const float CLOUD_WEATHER_TILE_STRATUS = 22000.0;
static const float CLOUD_WEATHER_TILE_STORM = 17000.0;

static const float CLOUD_DETAIL_TILE_RATIO = 42.0;

static const float CLOUD_DETAIL_STRENGTH = 0.27;
static const float CLOUD_BASE_EDGE_SOFTNESS = 0.10;
static const float CLOUD_BOTTOM_SOFTNESS = 0.25;

static const float CLOUD_DENSITY_SCALE = 0.03;

static const float CLOUD_FAR_MEAN_DENSITY = 0.027;

static const float CLOUD_FORWARD_G = 0.8;
static const float CLOUD_BACKWARD_G = -0.2;
static const float CLOUD_SCATTERING_LERP = 0.5;
static const float CLOUD_MIN_TRANSMITTANCE = 0.05;

static const float CLOUD_SHADOW_STEP_FRACTION = 0.0087;
static const float CLOUD_SHADOW_STEP_MULTIPLY = 1.3;

static const float3 CLOUD_AMBIENT_TOP = float3(0.993, 1.113, 1.333);
static const float3 CLOUD_AMBIENT_BOTTOM = float3(0.260, 0.447, 0.580);
static const float CLOUD_AMBIENT_GAIN = 0.42;
static const float CLOUD_SUN_GAIN = 0.50;

static const float CLOUD_SKY_AMBIENT_TOP_GAIN = 1.60;
static const float CLOUD_SKY_AMBIENT_BOTTOM_GAIN = 0.60;

static const float CLOUD_SHEAR_SCALE = 1.0;

static const float CLOUD_BASE_VARIATION_RANGE = 0.35;

static const float CLOUD_HEIGHT_FIELD_MEAN = 0.328;
static const float CLOUD_HEIGHT_FIELD_SPREAD = 0.37;

static const float CLOUD_THICKNESS_VARIATION_RANGE = 0.70;

static const float CLOUD_REFERENCE_THICKNESS = 1150.0;

static const float CLOUD_SIZE_MIN = 0.5;
static const float CLOUD_SIZE_MAX = 4.0;

float cloud_size_scale() {
    return CLOUD_SIZE_MIN
        * pow(CLOUD_SIZE_MAX / CLOUD_SIZE_MIN, clamp(settings.cloud_variation.y, 0.0, 1.0));
}

static const float CLOUD_AERIAL_FALLOFF = 1.0e-4;

float cloud_linearstep(float s, float e, float v) {
    return clamp((v - s) / (e - s), 0.0, 1.0);
}

float cloud_linearstep0(float e, float v) {
    return min(v / max(e, 0.0001), 1.0);
}

float cloud_remap(float v, float s, float e) {
    return (v - s) / (e - s);
}

float cloud_weather_tile(float kind) {
    if (kind > 1.5) {
        return CLOUD_WEATHER_TILE_STORM;
    }
    if (kind > 0.5) {
        return CLOUD_WEATHER_TILE_STRATUS;
    }
    return CLOUD_WEATHER_TILE_CUMULUS;
}

float4 cloud_weather(float3 world, float tile) {
    return cloud_weather_texture.SampleLevel(cloud_noise_sampler, world.xz / tile, 0.0);
}

float cloud_detail(float3 world, float tile) {
    return cloud_detail_texture.SampleLevel(cloud_noise_sampler, world / tile, 0.0).r;
}

float3 cloud_advected_noise_position(float3 world, float h, float thickness) {
    let wind_dir = settings.cloud_wind_dir.xyz;
    let wind_offset = settings.cloud_wind_offset.xyz;
    let shear = settings.cloud_shaping.x * CLOUD_SHEAR_SCALE * thickness * (h - 0.5);
    return world - wind_offset + wind_dir * shear;
}

float3 cloud_evolved_detail_position(float3 p, float tile) {
    if (settings.cloud_temporal_tuning.w <= 0.5) {
        return p;
    }

    return p - settings.cloud_detail_slip.xyz + settings.cloud_detail_billow.xyz * (tile * 0.035);
}

float cloud_terrain_lift_fraction(float3 world, float thickness) {
    if (settings.cloud_shadow.w <= 0.5 || settings.rain_occlusion.z <= 0.0 || settings.rain_occlusion.w <= 0.0) {
        return 0.0;
    }
    let uv = (world.xz - settings.rain_occlusion.xy) * settings.rain_occlusion.zw;
    if (any(uv < float2(0.0)) || any(uv > float2(1.0))) {
        return 0.0;
    }
    let dims_u = djk_dimensions(rain_occlusion_height);
    let dims = float2(float(dims_u.x), float(dims_u.y));
    let px = int2(clamp(uv * dims, float2(0.0), dims - float2(1.0)));
    let height_sample = djk_load(rain_occlusion_height, px, 0);

    let terrain_y = max(height_sample.x, height_sample.y);
    if (terrain_y <= -1.0e19) {
        return 0.0;
    }

    let base = settings.cloud_layer.x;
    let below = max(base - terrain_y, 0.0);
    let proximity = 1.0 - smoothstep(0.0, max(thickness * 1.6, 1.0), below);
    let penetration = clamp((terrain_y - base) / max(thickness, 1.0), 0.0, 1.0);
    return proximity * lerp(0.30, 0.55, penetration);
}

static const float CLOUD_HORIZON_RADIUS = 524288.0;
static const float CLOUD_SHELL_EPSILON = 4.0;

static const float CLOUD_BASE_TANGENT_FADE = 0.045;

static const float CLOUD_HORIZON_FADE_DEPTH = 64.0;

float3 cloud_shell_center(float3 ro) {

    return float3(ro.x, settings.cloud_layer.x - CLOUD_HORIZON_RADIUS, ro.z);
}

float2 ray_sphere_roots(float3 ro, float3 rd, float3 center, float radius) {
    let oc = ro - center;
    let b = dot(oc, rd);
    let c = dot(oc, oc) - radius * radius;
    let discriminant = b * b - c;
    if (discriminant < 0.0) {
        return float2(1.0e30, -1.0e30);
    }
    let root = sqrt(max(discriminant, 0.0));
    return float2(-b - root, -b + root);
}

bool ray_sphere_roots_valid(float2 roots) {

    return roots.x <= roots.y;
}

float cloud_shell_exit(float3 ro, float3 rd, float3 center, float2 inner_roots, bool inner_hit, float outer_exit, float min_t) {
    if (!inner_hit || inner_roots.x <= min_t) {
        return outer_exit;
    }
    let entry = ro + rd * inner_roots.x;
    let penetration = abs(dot(normalize(entry - center), rd));
    return lerp(
        outer_exit,
        inner_roots.x,
        smoothstep(0.0, CLOUD_BASE_TANGENT_FADE, penetration)
    );
}

float2 cloud_shell_interval(float3 ro, float3 rd) {
    let inner_radius = CLOUD_HORIZON_RADIUS;
    let outer_radius = inner_radius + max(settings.cloud_layer.y, 1.0);
    let center = cloud_shell_center(ro);
    let radial = ro - center;
    let camera_radius = length(radial);
    let radial_dir = radial / max(camera_radius, 1.0);
    let radial_motion = dot(radial_dir, rd);
    let outer_roots = ray_sphere_roots(ro, rd, center, outer_radius);
    if (!ray_sphere_roots_valid(outer_roots) || outer_roots.y <= CLOUD_SHELL_EPSILON) {
        return float2(1.0, 0.0);
    }

    let inner_roots = ray_sphere_roots(ro, rd, center, inner_radius);
    let inner_hit = ray_sphere_roots_valid(inner_roots);
    var t0 = 0.0;
    var t1 = 0.0;

    if (camera_radius <= inner_radius + CLOUD_SHELL_EPSILON) {

        if (radial_motion < -0.035) {
            return float2(1.0, 0.0);
        }
        t0 = max(inner_roots.y, 0.0);
        t1 = outer_roots.y;
    } else if (camera_radius < outer_radius - CLOUD_SHELL_EPSILON) {

        t0 = 0.0;
        t1 = cloud_shell_exit(
            ro,
            rd,
            center,
            inner_roots,
            inner_hit,
            outer_roots.y,
            CLOUD_SHELL_EPSILON
        );
    } else if (camera_radius <= outer_radius + CLOUD_SHELL_EPSILON) {

        if (radial_motion >= 0.0) {
            return float2(1.0, 0.0);
        }
        t0 = 0.0;
        t1 = cloud_shell_exit(
            ro,
            rd,
            center,
            inner_roots,
            inner_hit,
            outer_roots.y,
            CLOUD_SHELL_EPSILON
        );
    } else {

        if (outer_roots.x <= CLOUD_SHELL_EPSILON) {
            return float2(1.0, 0.0);
        }
        t0 = outer_roots.x;
        t1 = cloud_shell_exit(
            ro,
            rd,
            center,
            inner_roots,
            inner_hit,
            outer_roots.y,
            t0 + CLOUD_SHELL_EPSILON
        );
    }

    if (t1 <= t0) {
        return float2(1.0, 0.0);
    }

    let midpoint = ro + rd * ((t0 + t1) * 0.5);
    if ((midpoint - center).y <= 0.0) {
        return float2(1.0, 0.0);
    }
    return float2(t0, t1);
}

float cloud_normalized_height(float3 world) {
    let thickness = max(settings.cloud_layer.y, 1.0);
    let center = cloud_shell_center(settings.camera_pos_time.xyz);
    return (length(world - center) - CLOUD_HORIZON_RADIUS) / thickness;
}

float cloud_vertical_gradient(float h, float kind) {
    if (kind > 1.5) {
        return cloud_linearstep(0.0, 0.06, h) - cloud_linearstep(0.85, 1.15, h);
    }
    if (kind > 0.5) {
        return cloud_linearstep(0.0, 0.04, h) - cloud_linearstep(0.88, 1.10, h);
    }
    return cloud_linearstep(0.0, 0.1, h) - cloud_linearstep(0.8, 1.2, h);
}

float cloud_density_gain(float kind) {
    if (kind > 1.5) {
        return 1.38;
    }
    if (kind > 0.5) {
        return 0.82;
    }
    return 1.0;
}

float cloud_far_vertical_profile(float3 world) {

    let h = cloud_normalized_height(world);
    if (h <= 0.0 || h >= 1.0) {
        return 0.0;
    }
    let kind = settings.clouds.y;
    return max(cloud_vertical_gradient(h, kind) * cloud_density_gain(kind), 0.0);
}

float2 cloud_shape_sample_impl(float3 world, float h, float detail, bool use_terrain) {
    let thickness = max(settings.cloud_layer.y, 1.0);
    var terrain_lift = 0.0;
    if (use_terrain) {
        terrain_lift = cloud_terrain_lift_fraction(world, thickness);
    }
    let shaped_h = h - terrain_lift;
    if (shaped_h <= 0.0 || shaped_h >= 1.0) {
        return float2(0.0, -0.01);
    }

    let kind = settings.clouds.y;
    let coverage = clamp(settings.clouds.w, 0.0, 1.0);
    let tile = cloud_weather_tile(kind)
        * (thickness / CLOUD_REFERENCE_THICKNESS)
        * cloud_size_scale();
    let p = cloud_advected_noise_position(world, shaped_h, thickness);
    let weather = cloud_weather(p, tile);

    let base_offset = (clamp(weather.a, 0.0, 1.0) * 2.0 - 1.0)
        * clamp(settings.cloud_shaping.y, 0.0, 1.0)
        * CLOUD_BASE_VARIATION_RANGE;
    let height_norm = clamp(
        (weather.b - CLOUD_HEIGHT_FIELD_MEAN) / CLOUD_HEIGHT_FIELD_SPREAD + 0.5,
        0.0,
        1.0
    );
    let top_limit = 1.0 - height_norm
        * clamp(settings.cloud_variation.x, 0.0, 1.0)
        * CLOUD_THICKNESS_VARIATION_RANGE;

    let hb = (shaped_h - base_offset) / max(top_limit - base_offset, 0.08);
    if (hb <= 0.0 || hb >= 1.0) {
        return float2(0.0, -0.01);
    }

    let n = hb * hb * weather.b + pow(1.0 - hb, 16.0);
    var m = cloud_remap(weather.r - n, weather.g, 1.0) * cloud_vertical_gradient(hb, kind);
    let macro_edge = m + coverage - 1.0;

    if (settings.cloud_shaping.z > 0.5 && macro_edge <= 0.0) {
        return float2(0.0, macro_edge);
    }

    let erosion = smoothstep(1.0, 0.5, m) * clamp(detail, 0.0, 1.0);
    if (erosion > 0.0) {
        let detail_p = cloud_evolved_detail_position(p, tile);
        m -= cloud_detail(detail_p, tile / CLOUD_DETAIL_TILE_RATIO) * erosion * CLOUD_DETAIL_STRENGTH;
    }

    m = smoothstep(0.0, CLOUD_BASE_EDGE_SOFTNESS, m + coverage - 1.0);
    m *= cloud_linearstep0(CLOUD_BOTTOM_SOFTNESS, hb);

    return float2(clamp(m * cloud_density_gain(kind), 0.0, 1.0), macro_edge);
}

float2 cloud_shape_sample(float3 world, float h, float detail) {
    return cloud_shape_sample_impl(world, h, detail, true);
}

float cloud_shape_without_terrain(float3 world, float h, float detail) {
    return cloud_shape_sample_impl(world, h, detail, false).x;
}

float2 cloud_density_sample(float3 world, float h, float detail) {
    let djk_sample = cloud_shape_sample(world, h, detail);
    return float2(
        djk_sample.x * CLOUD_DENSITY_SCALE * max(settings.cloud_sun_color.w, 0.0),
        djk_sample.y
    );
}

float cloud_density_without_terrain(float3 world, float h, float detail) {
    return cloud_shape_without_terrain(world, h, detail)
        * CLOUD_DENSITY_SCALE
        * max(settings.cloud_sun_color.w, 0.0);
}

float cloud_henyey_greenstein(float mu, float g) {
    let g2 = g * g;
    let denom = max(1.0 + g2 - 2.0 * g * mu, 0.0001);
    return (1.0 - g2) / (denom * sqrt(denom));
}

float cloud_volumetric_shadow(float3 origin, float3 toward_sun, float thickness, uint steps, float detail) {
    var step_size = thickness * CLOUD_SHADOW_STEP_FRACTION;
    var travelled = step_size * 0.5;
    var transmittance = 1.0;

    for (var i = 0u; i < 8u; i = i + 1u) {
        if (i >= steps) {
            break;
        }
        let pos = origin + toward_sun * travelled;
        let h = cloud_normalized_height(pos);
        if (h > 1.0) {
            break;
        }
        transmittance *= exp(-cloud_density_without_terrain(pos, h, detail) * step_size);
        step_size *= CLOUD_SHADOW_STEP_MULTIPLY;
        travelled += step_size;
    }

    return transmittance;
}

float2 projected_cloud_shadow_interval(float3 ro, float3 rd) {
    let inner_radius = CLOUD_HORIZON_RADIUS;
    let thickness = max(settings.cloud_layer.y, 1.0);
    let outer_radius = inner_radius + thickness;

    let center = cloud_shell_center(settings.camera_pos_time.xyz);
    let receiver_radius = length(ro - center);
    let outer = ray_sphere_roots(ro, rd, center, outer_radius);
    if (!ray_sphere_roots_valid(outer) || outer.y <= 0.0) {
        return float2(1.0, 0.0);
    }
    let inner = ray_sphere_roots(ro, rd, center, inner_radius);
    let inner_hit = ray_sphere_roots_valid(inner);
    var t0 = 0.0;
    var t1 = 0.0;

    if (receiver_radius < inner_radius) {
        if (!inner_hit || inner.y <= 0.0) {
            return float2(1.0, 0.0);
        }
        t0 = inner.y;
        t1 = outer.y;
    } else if (receiver_radius <= outer_radius) {
        t0 = 0.0;
        t1 = outer.y;
        if (inner_hit && inner.x > 0.0) {
            t1 = min(t1, inner.x);
        }
    } else {
        if (outer.x <= 0.0) {
            return float2(1.0, 0.0);
        }
        t0 = outer.x;
        t1 = outer.y;
        if (inner_hit && inner.x > t0) {
            t1 = min(t1, inner.x);
        }
    }

    if (t1 <= t0) {
        return float2(1.0, 0.0);
    }
    let midpoint = ro + rd * ((t0 + t1) * 0.5);
    if ((midpoint - center).y <= 0.0) {
        return float2(1.0, 0.0);
    }
    return float2(t0, t1);
}

float projected_cloud_shadow_density(float3 world) {

    return cloud_shape_without_terrain(world, cloud_normalized_height(world), 0.0);
}

float cloud_receiver_code(int2 pixel) {
    let dims = djk_dimensions(reflection_policy_texture);
    let maximum = int2(int(dims.x) - 1, int(dims.y) - 1);
    return round(
        djk_load(reflection_policy_texture, clamp(pixel, int2(0), maximum), 0).g * 255.0
    );
}

float projected_cloud_shadow_factor(float3 world_position, float3 normal, int2 pixel) {

    let sun_intensity = max(settings.cloud_sun_direction.w, 0.0) / 250.0;
    if (settings.cloud_shadow.x <= 0.5 || sun_intensity <= 0.0001) {
        return 1.0;
    }

    let receiver_code = cloud_receiver_code(pixel);

    let toward_sun = -normalize(settings.cloud_sun_direction.xyz);
    if (toward_sun.y <= 0.02) {
        return 1.0;
    }

    var sun_facing = smoothstep(0.0, 0.3, dot(normal, toward_sun));
    if (receiver_code >= 26.0 && receiver_code <= 126.0) {
        sun_facing = (receiver_code - 26.0) / 100.0;
    }

    let sun_share = sun_intensity / (sun_intensity + 0.5);
    let strength = clamp(settings.cloud_shadow.y, 0.0, 1.0) * sun_facing * sun_share;
    if (strength <= 0.0001) {
        return 1.0;
    }

    let interval = projected_cloud_shadow_interval(world_position, toward_sun);
    if (interval.y <= interval.x) {
        return 1.0;
    }

    let segment = interval.y - interval.x;
    var density_sum = 0.0;
    for (var i = 0u; i < 4u; i = i + 1u) {
        let f = (float(i) + 0.5) * 0.25;
        density_sum += projected_cloud_shadow_density(
            world_position + toward_sun * (interval.x + segment * f)
        );
    }
    let mean_density = density_sum * 0.25;
    let optical_distance = min(segment, max(settings.cloud_layer.y, 1.0) * 4.0);
    let visibility = exp(-mean_density * optical_distance * 0.00115);
    return 1.0 - strength * (1.0 - visibility);
}

float portal_radial_depth(float2 uv) {
    let inverse_scale = settings.cloud_foreground.w;
    if (inverse_scale == 0.0) {
        return 1.0e30;
    }
    let dims = int2(djk_dimensions(portal_depth_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    let depth = djk_load(portal_depth_texture, pixel, 0);
    if (depth <= 0.0) {
        return 1.0e30;
    }
    if (inverse_scale < 0.0) {
        
        return 1.0;
    }
    let djk_point = mul(float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0), settings.inv_view_proj);
    return distance(djk_point.xyz / djk_point.w, settings.camera_pos_time.xyz) * inverse_scale;
}

float cloud_occluder_depth(float2 uv) {
    let main_depth = depth_at_uv(uv);
    let portal_depth = portal_radial_depth(uv);
    if (valid_depth(main_depth)) {
        return min(main_depth, portal_depth);
    }
    return portal_depth;
}

float cloud_scene_limit(float2 uv, float3 ro, float3 rd) {
    let depth = cloud_occluder_depth(uv);
    if (!valid_depth(depth)) {
        return 1.0e30;
    }

    let scene_world = world_position(uv, depth);
    return max(dot(scene_world - ro, rd), 0.0);
}

float4 current_cloud_transfer(float2 uv, bool animate_jitter) {

    if (settings.clouds.x <= 0.5) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }
    let ro = settings.camera_pos_time.xyz;
    let rd = cloud_world_ray(uv);
    let interval = cloud_shell_interval(ro, rd);
    let t0 = interval.x;
    let t1 = min(interval.y, cloud_scene_limit(uv, ro, rd));
    if (t1 <= t0 + CLOUD_SHELL_EPSILON) {
        return float4(0.0, 0.0, 0.0, 1.0);
    }

    let center = cloud_shell_center(ro);
    let inner_radius = CLOUD_HORIZON_RADIUS;
    let outer_radius = inner_radius + max(settings.cloud_layer.y, 1.0);
    let camera_radius = length(ro - center);
    let camera_radial = normalize(ro - center);

    let below_amount = 1.0 - smoothstep(
        0.0,
        CLOUD_HORIZON_FADE_DEPTH,
        camera_radius - inner_radius
    );
    var horizon_fade = 1.0;
    if (below_amount > 0.0) {
        let radial_motion = dot(camera_radial, rd);
        horizon_fade = lerp(1.0, smoothstep(-0.015, 0.035, radial_motion), below_amount);
    }

    var grazing_fade = 1.0;
    if (t0 > CLOUD_SHELL_EPSILON &&
        (camera_radius < inner_radius - CLOUD_SHELL_EPSILON || camera_radius > outer_radius + CLOUD_SHELL_EPSILON)) {
        let entry_pos = ro + rd * t0;
        let entry_normal = normalize(entry_pos - center);
        grazing_fade = smoothstep(0.004, 0.060, abs(dot(entry_normal, rd)));
    }
    let shell_visibility = horizon_fade * grazing_fade;

    let quality = clamp(settings.clouds.z, 0.0, 1.0);
    let thickness = max(settings.cloud_layer.y, 1.0);

    let far_detail_distance = lerp(16384.0, 32768.0, quality);
    let detailed_t1 = min(t1, max(t0, far_detail_distance));
    let detailed_length = max(detailed_t1 - t0, 0.0);

    let desired_steps = 10u + uint(round(quality * 30.0));
    let dt = detailed_length / max(float(desired_steps), 1.0);
    let shadow_steps = 3u + uint(round(quality * 3.0));

    var jitter_frame = 0u;
    if (animate_jitter) {
        jitter_frame = uint(settings.camera_pos_time.w * 1000.0);
    }
    let pixel = uint2(uv * max(settings.aa.yz, float2(1.0)));
    let offset = grain_hash(pixel, jitter_frame, 0x51f15e5du);
    var t = t0 + dt * offset;
    var transmittance = 1.0;
    var scattering = float3(0.0);

    let light_direction = normalize(settings.cloud_sun_direction.xyz);
    let toward_sun = -light_direction;
    let sun_color = max(settings.cloud_sun_color.rgb, float3(0.0));
    let sun_elevation = clamp(toward_sun.y, -1.0, 1.0);

    let direct_sun_amount = smoothstep(-0.06, 0.035, sun_elevation);
    let low_sun_amount = 1.0 - smoothstep(0.12, 0.72, sun_elevation);

    let sunset_tint = lerp(float3(1.0), float3(1.55, 0.72, 0.32), low_sun_amount);
    let warm_sun = max(sun_color * sunset_tint, float3(0.0001));
    let tinted_sun_color = normalize(warm_sun) * max(length(sun_color), 0.0001);
    let ambient_tint = lerp(float3(1.0), float3(0.90, 0.94, 1.08), low_sun_amount);

    let kind = settings.clouds.y;
    var base_color = float3(0.72, 0.76, 0.80);
    if (kind > 1.5) {
        base_color = float3(0.38, 0.42, 0.48);
    } else if (kind > 0.5) {
        base_color = float3(0.68, 0.71, 0.74);
    }

    let preset_tint = base_color / 0.76;
    let ambient_level = CLOUD_AMBIENT_GAIN * ambient_tint * preset_tint;

    let sky_amount = clamp(settings.cloud_sky_ambient.w, 0.0, 1.0);
    let sky_rgb = max(settings.cloud_sky_ambient.rgb, float3(0.0));
    let ambient_top = lerp(
        CLOUD_AMBIENT_TOP,
        sky_rgb * CLOUD_SKY_AMBIENT_TOP_GAIN,
        sky_amount
    ) * ambient_level;
    let ambient_bottom = lerp(
        CLOUD_AMBIENT_BOTTOM,
        sky_rgb * CLOUD_SKY_AMBIENT_BOTTOM_GAIN,
        sky_amount
    ) * ambient_level;
    let sun_radiance = tinted_sun_color * CLOUD_SUN_GAIN * direct_sun_amount;

    let mu = dot(rd, toward_sun);
    let phase = lerp(
        cloud_henyey_greenstein(mu, CLOUD_FORWARD_G),
        cloud_henyey_greenstein(mu, CLOUD_BACKWARD_G),
        CLOUD_SCATTERING_LERP
    );

    let empty_skip = settings.cloud_shaping.z > 0.5;
    var previous_advance = 1.0;
    var first_hit = -1.0;

    for (var i = 0u; i < 96u; i = i + 1u) {
        if (detailed_length <= CLOUD_SHELL_EPSILON ||
            (!empty_skip && i >= desired_steps) || t > detailed_t1 ||
            transmittance < CLOUD_MIN_TRANSMITTANCE) {
            break;
        }

        let pos = ro + rd * t;
        let h = cloud_normalized_height(pos);

        let detail_lod = 1.0 - smoothstep(10000.0, 30000.0, t);
        let density_sample = cloud_density_sample(pos, h, detail_lod);

        if (empty_skip && previous_advance > 1.0 && density_sample.y > -0.04) {
            t -= dt * (previous_advance - 1.0);
            previous_advance = 1.0;
            continue;
        }

        let sigma = density_sample.x;
        if (sigma > 0.0) {
            if (first_hit < 0.0) {
                first_hit = t;
            }
            let shadow = cloud_volumetric_shadow(
                pos,
                toward_sun,
                thickness,
                shadow_steps,
                min(detail_lod, 0.35)
            );
            let ambient = lerp(ambient_bottom, ambient_top, clamp(h, 0.0, 1.0));

            let radiance = ambient + sun_radiance * phase * shadow;
            let delta_transmittance = exp(-sigma * dt);
            scattering += transmittance * radiance * (1.0 - delta_transmittance);
            transmittance *= delta_transmittance;
        }

        var advance = 1.0;
        if (empty_skip && density_sample.y < -0.12) {
            advance = 2.0;
            if (density_sample.y < -0.40) {
                advance = 4.0;
            }
        }
        t += dt * advance;
        previous_advance = advance;
    }

    let far_t0 = detailed_t1;
    let far_length = max(t1 - far_t0, 0.0);
    if (far_length > CLOUD_SHELL_EPSILON && transmittance >= CLOUD_MIN_TRANSMITTANCE) {
        let far_p0 = ro + rd * (far_t0 + far_length * 0.25);
        let far_p1 = ro + rd * (far_t0 + far_length * 0.75);
        let far_profile = 0.5 * (
            cloud_far_vertical_profile(far_p0) +
            cloud_far_vertical_profile(far_p1)
        );
        let coverage = clamp(settings.clouds.w, 0.0, 1.0);

        let far_sigma = far_profile * CLOUD_FAR_MEAN_DENSITY * coverage * coverage
            * CLOUD_DENSITY_SCALE * max(settings.cloud_sun_color.w, 0.0);
        let far_alpha = 1.0 - exp(-far_sigma * far_length);
        if (far_alpha > 0.0001) {

            let far_ambient = lerp(ambient_bottom, ambient_top, 0.5);
            let far_radiance = far_ambient + sun_radiance * phase * 0.70;
            scattering += transmittance * far_radiance * far_alpha;
            transmittance *= 1.0 - far_alpha;
        }
    }

    let aerial = clamp(settings.cloud_shaping.w, 0.0, 1.0);
    if (aerial > 0.0 && first_hit > 0.0) {
        let haze_amount = clamp(0.8 - exp(-CLOUD_AERIAL_FALLOFF * first_hit), 0.0, 1.0) * aerial;
        let haze = ambient_top * (1.0 - transmittance);
        scattering = lerp(scattering, haze, haze_amount);
    }

    let effective_transmittance = lerp(1.0, transmittance, shell_visibility);
    return float4(scattering * shell_visibility, effective_transmittance);
}

float2 cloud_history_uv(float2 uv) {
    let ro = settings.camera_pos_time.xyz;
    let rd = cloud_world_ray(uv);
    let interval = cloud_shell_interval(ro, rd);
    if (interval.y <= interval.x) {
        return float2(-1.0);
    }

    var world = ro + rd * ((interval.x + interval.y) * 0.5);

    world -= settings.cloud_wind_delta.xyz;

    let prev_clip = mul(float4(world, 1.0), settings.cloud_prev_view_proj);
    if (prev_clip.w <= 1e-5) {
        return float2(-1.0);
    }
    let prev_ndc = prev_clip.xy / prev_clip.w;
    return float2(prev_ndc.x * 0.5 + 0.5, 0.5 - prev_ndc.y * 0.5);
}

[shader("fragment")]
float4 fs_cloud_march(VertexOut input) : SV_Target0 {

    let temporal = settings.cloud_temporal.x > 0.5 && settings.cloud_temporal.y > 0.5;
    var uv = input.uv;
    if (temporal) {
        let grid = max(uint(round(settings.cloud_temporal.w)), 1u);
        let pattern = uint(round(settings.cloud_temporal.z)) % (grid * grid);
        let fresh_offset = uint2(pattern % grid, pattern / grid);
        let size = uint2(djk_dimensions(cloud_transfer_texture));
        let texel = min(uint2(input.position.xy) * grid + fresh_offset, size - uint2(1u));
        
        uv = (float2(texel) + float2(0.5)) / float2(size);
    }

    var animate = false;
    if (temporal) {
        let prev_uv = cloud_history_uv(uv);
        if (all(prev_uv >= float2(0.0)) && all(prev_uv <= float2(1.0))) {
            let viewport = max(settings.aa.yz, float2(1.0));
            animate = length((prev_uv - uv) * viewport) < 0.25;
        }
    }
    return current_cloud_transfer(uv, animate);
}

int2 cloud_lattice_texel(int2 block, int2 size, int grid, int2 fresh) {
    let max_block = (size - int2(1)) / grid;
    return min(clamp(block, int2(0), max_block) * grid + fresh, size - int2(1));
}

struct CloudLattice {
    float4 value;
    float4 minimum;
    float4 maximum;
};

CloudLattice cloud_sample_lattice(int2 texel, int2 size, int grid, int2 fresh, bool depth_aware) {
    let lattice = (float2(texel) - float2(fresh)) / float(grid);
    let base = int2(floor(lattice));
    let frac = frac(lattice);

    let max_block = (size - int2(1)) / grid;
    let b00 = clamp(base, int2(0), max_block);
    let b10 = clamp(base + int2(1, 0), int2(0), max_block);
    let b01 = clamp(base + int2(0, 1), int2(0), max_block);
    let b11 = clamp(base + int2(1, 1), int2(0), max_block);
    let t00 = cloud_lattice_texel(base, size, grid, fresh);
    let t10 = cloud_lattice_texel(base + int2(1, 0), size, grid, fresh);
    let t01 = cloud_lattice_texel(base + int2(0, 1), size, grid, fresh);
    let t11 = cloud_lattice_texel(base + int2(1, 1), size, grid, fresh);

    let c00 = djk_load(cloud_march_texture, b00, 0);
    let c10 = djk_load(cloud_march_texture, b10, 0);
    let c01 = djk_load(cloud_march_texture, b01, 0);
    let c11 = djk_load(cloud_march_texture, b11, 0);

    var djk_out : CloudLattice = {};
    djk_out.minimum = min(min(c00, c10), min(c01, c11));
    djk_out.maximum = max(max(c00, c10), max(c01, c11));
    djk_out.value = lerp(lerp(c00, c10, frac.x), lerp(c01, c11, frac.x), frac.y);

    if (depth_aware) {

        let inv = 1.0 / float2(size);
        let centre = cloud_occluder_depth((float2(texel) + 0.5) * inv);
        let texels : int2[4] = {t00, t10, t01, t11};
        let colors : float4[4] = {c00, c10, c01, c11};
        var worst = 0.0;
        var nearest = c00;
        var nearest_delta = 1.0e30;
        for (var i = 0; i < 4; i = i + 1) {
            let d = cloud_occluder_depth((float2(texels[i]) + 0.5) * inv);
            let delta = abs(d - centre);
            worst = max(worst, delta);
            if (delta < nearest_delta) {
                nearest_delta = delta;
                nearest = colors[i];
            }
        }
        
        if (worst > max(centre, 1.0) * 0.02) {
            djk_out.value = nearest;
        }
    }

    return djk_out;
}

[shader("fragment")]
float4 fs_cloud_resolve(VertexOut input) : SV_Target0 {
    let size = int2(djk_dimensions(cloud_march_texture));
    let texel = clamp(int2(input.position.xy), int2(0), size - int2(1));

    let temporal_enabled = settings.cloud_temporal.x > 0.5;
    let history_valid = settings.cloud_temporal.y > 0.5;
    if (!temporal_enabled || !history_valid) {
        
        return djk_load(cloud_march_texture, texel, 0);
    }

    let grid = int(max(round(settings.cloud_temporal.w), 1.0));
    let pattern = int(round(settings.cloud_temporal.z)) % (grid * grid);
    let fresh = int2(pattern % grid, pattern / grid);
    let lattice = cloud_sample_lattice(
        texel,
        size,
        grid,
        fresh,
        settings.cloud_shadow.z > 0.5
    );

    let prev_uv = cloud_history_uv(input.uv);
    if (any(prev_uv < float2(0.0)) || any(prev_uv > float2(1.0))) {
        return lattice.value;
    }

    var confidence = 1.0;

    let motion_reject = clamp(settings.cloud_temporal_tuning.y, 0.0, 1.0);
    if (motion_reject > 0.0) {
        let viewport = max(settings.aa.yz, float2(1.0));
        let motion_px = length((prev_uv - input.uv) * viewport);
        confidence = confidence - smoothstep(0.05, 0.75, motion_px) * motion_reject;
    }

    if (settings.cloud_temporal_tuning.z > 0.5) {
        let ro = settings.camera_pos_time.xyz;
        let rd = cloud_world_ray(input.uv);
        let interval = cloud_shell_interval(ro, rd);
        if (interval.y > interval.x) {
            let shell_t = (interval.x + interval.y) * 0.5;
            if (cloud_scene_limit(input.uv, ro, rd) < shell_t * 0.98) {
                confidence = 0.0;
            }
        }
    }

    if (confidence <= 0.02) {
        return lattice.value;
    }

    var history = cloud_transfer_texture.Sample(scene_sampler, prev_uv);
    history = clamp(history, lattice.minimum, lattice.maximum);

    let blend = clamp(settings.cloud_temporal_tuning.x, 0.0, 0.98);
    return lerp(lattice.value, history, blend * confidence);
}

float3 saber_glow_over_clouds(float2 uv, float scene_depth, float3 background) {
    let count = uint(settings.cloud_foreground.x);
    if (count == 0u) {
        return float3(0.0);
    }
    let viewport = max(settings.aa.yz, float2(1.0));
    let pixel = uv * viewport;
    var weight = 0.0;
    var sky_centre = pixel;
    var sky_side = float2(1.0, 0.0);
    var sky_reach = 0.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let segment = settings.cloud_blades[i * 2u];
        let extent = settings.cloud_blades[i * 2u + 1u];
        
        if (valid_depth(scene_depth) && scene_depth < extent.y - 4.0) {
            continue;
        }
        let along = segment.zw - segment.xy;
        let from_start = pixel - segment.xy;
        let h = clamp(dot(from_start, along) / max(dot(along, along), 1.0e-4), 0.0, 1.0);
        let closest = segment.xy + along * h;
        let offset = pixel - closest;
        let distance_px = length(offset);
        
        let w = 1.0 - smoothstep(extent.x * 0.35, extent.x, distance_px);
        if (w > weight) {
            weight = w;
            sky_centre = closest;
            sky_side = float2(-along.y, along.x) / max(length(along), 1.0e-3);
            sky_reach = extent.x * 1.5;
        }
    }
    if (weight <= 0.0) {
        return float3(0.0);
    }

    var sky = float3(0.0);
    var sky_samples = 0.0;
    for (var side = 0u; side < 2u; side = side + 1u) {
        let direction = select(side == 0u, 1.0, -1.0);
        let reference_uv = clamp(
            (sky_centre + sky_side * sky_reach * direction) / viewport,
            float2(0.0),
            float2(1.0)
        );
        if (!valid_depth(depth_at_uv(reference_uv))) {
            sky += scene_texture.SampleLevel(scene_sampler, reference_uv, 0.0).rgb;
            sky_samples += 1.0;
        }
    }
    if (sky_samples <= 0.0) {
        return float3(0.0);
    }
    return max(background - sky / sky_samples, float3(0.0)) * weight;
}

float3 saber_glow_over_receiver(float2 uv, float scene_depth) {
    let count = uint(settings.cloud_foreground.x);
    if (count == 0u || !valid_depth(scene_depth)) {
        return float3(0.0);
    }
    let viewport = max(settings.aa.yz, float2(1.0));
    let pixel = uv * viewport;
    var weight = 0.0;
    var blade_centre = pixel;
    var blade_side = float2(1.0, 0.0);
    var blade_reach = 0.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let segment = settings.cloud_blades[i * 2u];
        let extent = settings.cloud_blades[i * 2u + 1u];
        
        if (scene_depth < extent.y - 4.0) {
            continue;
        }
        let along = segment.zw - segment.xy;
        let from_start = pixel - segment.xy;
        let h = clamp(dot(from_start, along) / max(dot(along, along), 1.0e-4), 0.0, 1.0);
        let closest = segment.xy + along * h;
        let distance_px = length(pixel - closest);
        let w = 1.0 - smoothstep(extent.x * 0.35, extent.x, distance_px);
        if (w > weight) {
            weight = w;
            blade_centre = closest;
            blade_side = float2(-along.y, along.x) / max(length(along), 1.0e-3);
            blade_reach = extent.x * 1.5;
        }
    }
    if (weight <= 0.0) {
        return float3(0.0);
    }

    var receiver = float3(0.0);
    var receiver_samples = 0.0;
    for (var side = 0u; side < 2u; side = side + 1u) {
        let direction = select(side == 0u, 1.0, -1.0);
        let reference_uv = clamp(
            (blade_centre + blade_side * blade_reach * direction) / viewport,
            float2(0.0),
            float2(1.0)
        );
        let reference_depth = depth_at_uv(reference_uv);

        if (valid_depth(reference_depth)
            && abs(reference_depth - scene_depth) <= max(scene_depth, 1.0) * 0.02) {
            receiver += scene_texture.SampleLevel(scene_sampler, reference_uv, 0.0).rgb;
            receiver_samples += 1.0;
        }
    }
    if (receiver_samples <= 0.0) {
        return float3(0.0);
    }
    let centre = scene_texture.SampleLevel(scene_sampler, uv, 0.0).rgb;
    return max(centre - receiver / receiver_samples, float3(0.0)) * weight;
}

float3 render_clouds(float3 background, float2 uv) {
    if (settings.clouds.x <= 0.5) {
        return background;
    }

    let scene_depth = depth_at_uv(uv);
    if (valid_depth(cloud_occluder_depth(uv))) {
        let ro = settings.camera_pos_time.xyz;
        let rd = cloud_world_ray(uv);
        let interval = cloud_shell_interval(ro, rd);
        if (interval.y <= interval.x || cloud_scene_limit(uv, ro, rd) <= interval.x + CLOUD_SHELL_EPSILON) {
            return background;
        }
    }

    var transfer = cloud_transfer_texture.Sample(scene_sampler, uv);
    if (settings.underwater.x > -1.0e20) {

        let seen = cloud_seen_through_water(cloud_world_ray(uv));
        transfer = float4(transfer.rgb * seen.rgb * seen.a, lerp(1.0, transfer.a, seen.a));
    }

    let transmittance = clamp(transfer.a, 0.0, 1.0);
    let blade = saber_glow_over_clouds(uv, scene_depth, background);
    return background * transmittance + max(transfer.rgb, float3(0.0))
        + blade * (1.0 - transmittance);
}

float4 cloud_seen_through_water(float3 rd) {
    if (rd.y <= 0.0) {
        return float4(0.0);
    }
    let rise = max(settings.underwater.x - settings.camera_pos_time.y, 0.0);
    let path = rise / max(rd.y, 0.02);
    let ratios = float3(38.0 / 7.5, 38.0 / 22.0, 1.0);
    let transmission = exp2(-4.321928 * ratios * path / max(settings.underwater.y, 1.0));
    let window = smoothstep(0.58, 0.72, rd.y);
    return float4(transmission, window);
}

float3 apply_volumetric_fog(float3 color, float2 uv, float depth) {
    if (settings.scene.y <= 0.5 || !valid_depth(depth)) {
        return color;
    }

    let volume = sample_integrated_fog(uv, min(depth, FROXEL_FAR));
    let transmittance = clamp(volume.a, 0.0, 1.0);
    return color * transmittance + max(volume.rgb, float3(0.0));
}

float3 apply_ocean_void_fog(float3 color, float2 uv) {
    let extent = settings.underwater.w;
    if (settings.scene.y <= 0.5 || extent <= 0.0) {
        return color;
    }
    let ray = world_ray(uv);
    let eye = settings.camera_pos_time.xyz;
    if (ray.y > -1.0e-4 || eye.y <= settings.underwater.z) {
        return color;
    }
    let distance_to_plane = (settings.underwater.z - eye.y) / ray.y;
    let hit = eye + ray * distance_to_plane;
    if (max(abs(hit.x - settings.cloud_foreground.y), abs(hit.z - settings.cloud_foreground.z)) > extent) {
        return color;
    }
    return apply_volumetric_fog(color, uv, min(distance_to_plane, 999990.0));
}

float2 precipitation_haze_field(float2 uv) {
    let mask_dims = djk_dimensions(rain_haze_mask, 0);
    if (mask_dims.x == 0u || mask_dims.y == 0u) {
        return float2(1.0, 0.5);
    }
    let field = rain_haze_mask.SampleLevel(scene_sampler, clamp(uv, float2(0.0), float2(1.0)), 0.0).rg;
    return clamp(field, float2(0.0), float2(1.0));
}

float3 apply_precipitation_haze(float3 color, float2 uv, float3 world, float depth) {
    let rain_enabled = settings.rain.x > 0.5;
    let snow_clouds = clamp(settings.snow_haze.x, 0.0, 5.0);
    if (!valid_depth(depth) || (!rain_enabled && snow_clouds <= 0.001)) {
        return color;
    }

    let haze_field = precipitation_haze_field(uv);
    let exposure = haze_field.x;
    if (exposure <= 0.001) {
        return color;
    }
    var result = color;
    if (rain_enabled) {

        let intensity = clamp(settings.rain.y, 0.0, 1.0);

        let haze_strength = clamp(settings.rain.z, 0.0, 1.0);
        let gust = haze_field.y;

        let heavy = smoothstep(0.72, 1.0, intensity);
        let haze_start = lerp(768.0, 620.0, heavy);
        let distance = max(depth - haze_start, 0.0);
        let density = lerp(0.000110, 0.000335, intensity) * lerp(1.0, 1.34, heavy) * haze_strength;

        let curtain = lerp(0.78, 1.0, gust);
        let extinction = 1.0 - exp(-distance * density * curtain);
        let maximum = lerp(0.31, 0.74, intensity) * lerp(1.0, 1.10, heavy) * haze_strength;
        let amount = clamp(extinction, 0.0, maximum) * exposure;

        let sun_tint = max(settings.cloud_sun_color.rgb, float3(0.04));
        let sun_brightness = clamp(luminance(sun_tint), 0.0, 1.0);
        let rain_air = float3(0.39, 0.47, 0.57) * lerp(0.94, 1.0, sun_brightness);
        let scene_luma = luminance(color);
        let haze_color = rain_air * lerp(0.62, 1.08, clamp(scene_luma, 0.0, 1.0));
        result = lerp(result, haze_color, amount);
    }

    if (snow_clouds > 0.001) {

        let travel = max(depth - 490.0, 0.0);
        let density = 0.000145 * sqrt(snow_clouds);
        let curtain = lerp(0.90, 1.0, haze_field.y);
        let extinction = 1.0 - exp(-travel * density * curtain);
        let maximum = clamp(0.40 + 0.105 * (snow_clouds - 1.0), 0.0, 0.78);
        let amount = min(extinction, maximum) * exposure;

        let sun_brightness = clamp(luminance(max(settings.cloud_sun_color.rgb,
            float3(0.04))), 0.0, 1.0);
        let snow_air = float3(0.78, 0.84, 0.91) * lerp(0.77, 0.93, sun_brightness);
        result = lerp(result, snow_air, amount);
    }
    return result;
}

float3 apply_legacy_weather_air(float3 color_in, float2 uv, float depth) {
    var color = color_in;
    let sand = clamp(settings.legacy_weather.x, 0.0, 1.35);
    let space = clamp(settings.legacy_weather.y, 0.0, 1.25);
    let acid = clamp(settings.legacy_weather.z, 0.0, 1.0);
    let has_surface = valid_depth(depth);

    if (sand > 0.001) {

        let travel = select(has_surface, max(depth - 135.0, 0.0), 1650.0);
        let extinction = 1.0 - exp(-travel * 0.00062 * sand);
        let ceiling = select(has_surface, 0.72, 0.54) * min(sand, 1.0);
        let amount = min(extinction, ceiling);
        let luma = clamp(luminance(color), 0.0, 1.25);
        let dust_air = float3(0.48, 0.34, 0.185) * lerp(0.70, 1.05, min(luma, 1.0));
        color = lerp(color, dust_air, amount);
    }

    if (space > 0.001 && has_surface) {

        let travel = max(depth - 820.0, 0.0);
        let extinction = 1.0 - exp(-travel * 0.000075 * space);
        let amount = min(extinction, 0.12 * min(space, 1.0));
        let cold_dust = float3(0.18, 0.225, 0.29);
        color = lerp(color, cold_dust, amount);
    }

    if (acid > 0.001) {

        let field = precipitation_haze_field(uv);
        let exposure = field.x;
        if (exposure > 0.001) {
            let travel = select(has_surface, max(depth - 310.0, 0.0), 1050.0);
            let extinction = 1.0 - exp(-travel * 0.00036 * acid);
            let ceiling = select(has_surface, 0.42, 0.24);
            let amount = min(extinction, ceiling) * exposure;
            let luma = clamp(luminance(color), 0.0, 1.0);
            let toxic_air = float3(0.18, 0.35, 0.145) * lerp(0.72, 1.04, luma);
            color = lerp(color, toxic_air, amount);
        }
    }

    return color;
}

#ifndef DJK_POST_FEATURES
#define DJK_POST_FEATURES 0xffffffffu
#endif

int2 post_depth_pixel(float2 uv) {
    let dims = djk_dimensions(linear_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let max_pixel = int2(int(dims.x) - 1, int(dims.y) - 1);
    let raw_pixel = int2(
        int(uv.x * dims_f.x),
        int(uv.y * dims_f.y)
    );
    return clamp(raw_pixel, int2(0), max_pixel);
}

float3 post_exposed_display(float3 input_color) {
    var color = input_color;
    color *= exp2(settings.grain.w + (auto_exposure_state[0].exposure_ev * settings.exposure_controls.x));
    return display_mapping(color);
}

float3 post_vignette(float3 input_color, float2 uv) {
    var color = input_color;
    if (settings.film.z > 0.5) {
        let edge = smoothstep(0.28, 0.78, distance(uv, float2(0.5)));
        color *= 1.0 - edge * 0.28;
    }
    return color;
}

float4 full_post_common(VertexOut input) {
    let gamma = max(settings.color.x, 0.05);
    let bloom_enabled = settings.color.z > 0.5;
    let ssao_enabled = settings.color.w > 0.5;
    let halation_enabled = settings.film.x > 0.5;
    let fxaa_enabled = settings.aa.x > 0.5;
    let viewport = max(settings.aa.yz, float2(1.0));
    let texel = 1.0 / viewport;

    let pixel = post_depth_pixel(input.uv);
    let centre_depth = depth_at_pixel(pixel);

    var color = scene(input.uv);

#if (DJK_POST_FEATURES & 1024u)
    if (settings.taa_params.y > 0.5) {
        color = reflection_debug_color(pixel, centre_depth, color);
        return float4(color, 1.0);
    }
#endif

#if (DJK_POST_FEATURES & 1u)
    if (fxaa_enabled) {
        color = fxaa_color(input.uv, texel);
    }
#endif

#if (DJK_POST_FEATURES & 2u)
    {
        color = camera_motion_blur(input.uv, color, centre_depth);
    }
#endif
#if (DJK_POST_FEATURES & 4u)
    {
        color = depth_of_field(input.uv, color, centre_depth);
    }
#endif

#if (DJK_POST_FEATURES & 8u)
    {
        if (valid_depth(centre_depth)) {
            let world = world_position(input.uv, centre_depth);
            let normal = surface_normal(pixel);
            let puddle = post_puddle_amount(world, normal.y);
            color = finalize_puddle_film(color, world, puddle);
            color = temporal_ssr_color(pixel, centre_depth, color, puddle);
            let contact_factor = contact_shadow_factor(pixel, world, centre_depth);
            if (settings.scene.x > 1.5) {
                return float4(contact_shadow_debug_color(contact_factor), 1.0);
            }
            color *= contact_factor;
            if (ssao_enabled) {
                color *= ssao_factor(pixel, centre_depth);
            }
            color = apply_volumetric_fog(color, input.uv, centre_depth);
            if (settings.legacy_weather.w > 0.5) {
                color = apply_precipitation_haze(color, input.uv, world, centre_depth);
            }
        } else {
            color = apply_ocean_void_fog(color, input.uv);
        }
    }
#endif

#if (DJK_POST_FEATURES & 16u)
    {
        color = render_clouds(color, input.uv);
    }
#endif
#if (DJK_POST_FEATURES & 32u)
    {
        color = apply_legacy_weather_air(color, input.uv, centre_depth);
    }
#endif

    if (settings.color.y == 5.0) {
        color += bloom_half_texture.SampleLevel(scene_sampler, input.uv, 0.0).rgb;
    } 
#if (DJK_POST_FEATURES & 64u)
    else if (bloom_enabled) {
        let levels = bloom_levels(input.uv);
        
        color += bloom_color(levels) * (0.32 * (1.0 + 0.6 * settings.weather_look.y));
        if (halation_enabled) {
            let red_return = halation_red_levels(levels);
            color = apply_film_halation(color, red_return);
        }
    }
#endif 
#if (DJK_POST_FEATURES & 128u)
    else if (halation_enabled) {
        let red_return = halation_red(input.uv);
        color = apply_film_halation(color, red_return);
    }
#endif

#if (DJK_POST_FEATURES & 256u)
    {
        color = native_night_scene(color, input.uv);
    }
#endif
    color = post_exposed_display(color);

    color = output_gamma_color(color, gamma);
    color = purple_fringe_color(input.uv, color);
    color = apply_rain_grade(color, settings.weather_look.y);
    color = apply_color_lut(color);
    color = post_vignette(color, input.uv);
    color = film_grain(color, input.uv);
    
    color = post_overbright_gain(color);
    if (abs(settings.color.y - 3.0) > 0.25) {
        color = output_dither_srgb8(color, input.position.xy);
    }
    return float4(color, 1.0);
}

[shader("fragment")]
float4 fs_main(VertexOut input) : SV_Target0 {
    return full_post_common(input);
}

[shader("fragment")]
float4 fs_main_thermal(VertexOut input) : SV_Target0 {
    let color = thermal_post_color(input.uv, input.position.xy);
    return float4(select(bool3(settings.snow_haze.w > 0.5), color * 2.0, color), 1.0);
}

[shader("fragment")]
float4 fs_main_nir(VertexOut input) : SV_Target0 {
    return float4(nir_photo_color(input.uv), 1.0);
}

[shader("fragment")]
float4 fs_rain_only(VertexOut input) : SV_Target0 {
    let gamma = max(settings.color.x, 0.05);
    let pixel = post_depth_pixel(input.uv);
    let centre_depth = depth_at_pixel(pixel);

    var color = scene(input.uv);
    if (valid_depth(centre_depth)) {
        let world = world_position(input.uv, centre_depth);
        let normal = surface_normal(pixel);
        let puddle = post_puddle_amount(world, normal.y);
        color = finalize_puddle_film(color, world, puddle);
        color = apply_volumetric_fog(color, input.uv, centre_depth);
        if (settings.legacy_weather.w > 0.5) {
            color = apply_precipitation_haze(color, input.uv, world, centre_depth);
        }
    } else {
        color = apply_ocean_void_fog(color, input.uv);
    }
    color = apply_legacy_weather_air(color, input.uv, centre_depth);

    color = native_night_scene(color, input.uv);
    color = post_exposed_display(color);
    color = output_gamma_color(color, gamma);
    color = apply_rain_grade(color, settings.weather_look.y);
    color = apply_color_lut(color);
    color = post_vignette(color, input.uv);
    color = post_overbright_gain(color);
    if (abs(settings.color.y - 3.0) > 0.25) {
        color = output_dither_srgb8(color, input.position.xy);
    }
    return float4(color, 1.0);
}

struct TaaFragmentOut {
    float4 display : SV_Target0;
    float4 history : SV_Target1;
};

TaaFragmentOut taa_post_common(VertexOut input) {
    let gamma = max(settings.color.x, 0.05);
    let bloom_enabled = settings.color.z > 0.5;
    let ssao_enabled = settings.color.w > 0.5;
    let halation_enabled = settings.film.x > 0.5;
    let fxaa_enabled = settings.aa.x > 0.5;
    let viewport = max(settings.aa.yz, float2(1.0));
    let texel = 1.0 / viewport;

    let pixel = post_depth_pixel(input.uv);
    let centre_depth = depth_at_pixel(pixel);

    if (settings.taa_params.y > 0.5) {
        let debug_color = reflection_debug_color(pixel, centre_depth, scene(input.uv));
        var debug_out : TaaFragmentOut = {};
        debug_out.display = float4(debug_color, 1.0);
        debug_out.history = float4(debug_color, 1.0);
        return debug_out;
    }

#if DJK_RT_REGIONAL
    if (settings.aa.w > 2.5) {
        let affected = rt_taa_mask(input.uv, centre_depth);
        let debug = select(bool3(affected), float3(0.0, 1.0, 0.0), float3(0.0));
        return TaaFragmentOut(float4(debug, 1.0), float4(0.0));
    }
#endif
    let taa = taa_resolve_bevy(input.uv);
    let temporal_history = taa.color;
    var color = taa_display_color(taa.color);

    if (fxaa_enabled) {
        color = fxaa_color(input.uv, texel);
    }

    color = camera_motion_blur(input.uv, color, centre_depth);
    color = depth_of_field(input.uv, color, centre_depth);

    if (valid_depth(centre_depth)) {
        let world = world_position(input.uv, centre_depth);
        let normal = surface_normal(pixel);
        let puddle = post_puddle_amount(world, normal.y);
        color = finalize_puddle_film(color, world, puddle);
        color = temporal_ssr_color(pixel, centre_depth, color, puddle);
        let contact_factor = contact_shadow_factor(pixel, world, centre_depth);
        if (settings.scene.x > 1.5) {
            let debug_color = float4(contact_shadow_debug_color(contact_factor), 1.0);
            return TaaFragmentOut(debug_color, debug_color);
        }
        color *= contact_factor;
        if (ssao_enabled) {
            color *= ssao_factor(pixel, centre_depth);
        }
        color = apply_volumetric_fog(color, input.uv, centre_depth);
        if (settings.legacy_weather.w > 0.5) {
            color = apply_precipitation_haze(color, input.uv, world, centre_depth);
        }
    } else {
        color = apply_ocean_void_fog(color, input.uv);
    }

    color = render_clouds(color, input.uv);
    color = apply_legacy_weather_air(color, input.uv, centre_depth);

    if (settings.color.y == 5.0) {
        color += bloom_half_texture.SampleLevel(scene_sampler, input.uv, 0.0).rgb;
    } else if (bloom_enabled) {
        let levels = bloom_levels(input.uv);
        
        color += bloom_color(levels) * (0.32 * (1.0 + 0.6 * settings.weather_look.y));
        if (halation_enabled) {
            let red_return = halation_red_levels(levels);
            color = apply_film_halation(color, red_return);
        }
    } else if (halation_enabled) {
        let red_return = halation_red(input.uv);
        color = apply_film_halation(color, red_return);
    }

    color = native_night_scene(color, input.uv);
    color = post_exposed_display(color);

    color = output_gamma_color(color, gamma);
    color = purple_fringe_color(input.uv, color);
    color = apply_rain_grade(color, settings.weather_look.y);
    color = apply_color_lut(color);
    color = post_vignette(color, input.uv);
    color = film_grain(color, input.uv);
    color = post_overbright_gain(color);
    var djk_out : TaaFragmentOut = {};

    var display_color = color;
    if (abs(settings.color.y - 3.0) > 0.25) {
        display_color = output_dither_srgb8(color, input.position.xy);
    }
    djk_out.display = float4(display_color, 1.0);
    djk_out.history = float4(temporal_history, taa.history_confidence);
    return djk_out;
}

[shader("fragment")]
TaaFragmentOut fs_main_taa(VertexOut input) {
    return taa_post_common(input);
}

[shader("fragment")]
TaaFragmentOut fs_main_taa_thermal(VertexOut input) {
    var current = djk_load(scene_texture, taa_pixel_from_uv(input.uv, djk_dimensions(scene_texture)), 0).rgb;
    if (settings.taa_params.x > 0.5) {
        current = taa_tonemap(current);
    }
    var djk_out : TaaFragmentOut = {};
    let thermal = thermal_post_color(input.uv, input.position.xy);
    djk_out.display = float4(select(bool3(settings.snow_haze.w > 0.5), thermal * 2.0, thermal), 1.0);
    djk_out.history = float4(current, 1.0);
    return djk_out;
}

[shader("fragment")]
TaaFragmentOut fs_main_taa_nir(VertexOut input) {
    var current = djk_load(scene_texture, taa_pixel_from_uv(input.uv, djk_dimensions(scene_texture)), 0).rgb;
    if (settings.taa_params.x > 0.5) { current = taa_tonemap(current); }
    var djk_out : TaaFragmentOut = {};
    djk_out.display = float4(nir_photo_color(input.uv), 1.0);
    djk_out.history = float4(current, 1.0);
    return djk_out;
}

[shader("fragment")]
float4 fs_cloud_shadow_opaque(VertexOut input) : SV_Target0 {
    let dims = djk_dimensions(linear_depth_texture);
    let pixel = clamp(
        int2(input.position.xy),
        int2(0),
        int2(int(dims.x) - 1, int(dims.y) - 1)
    );
    let depth = depth_at_pixel(pixel);
    if (!valid_depth(depth)) {
        return float4(1.0);
    }
    let uv = (float2(pixel) + float2(0.5)) /
        float2(float(dims.x), float(dims.y));
    let world = world_position(uv, depth);
    let normal = surface_normal(pixel);
    let factor = projected_cloud_shadow_factor(world, normal, pixel);
    return float4(float3(factor), 1.0);
}

float3 nir_photo_color(float2 uv) {
    let dims = int2(djk_dimensions(linear_depth_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    let depth = djk_load(linear_depth_texture, pixel, 0).x;
    let rgb = max(scene(uv), float3(0.0));
    let visible = luminance(rgb);
    var reflected = 0.0;
    if (!valid_depth(depth)) {

        reflected = 0.018 + 0.12 * smoothstep(0.4, 1.3, visible)
            + 0.85 * smoothstep(1.4, 5.0, visible);
    } else {
        let policy = djk_load(reflection_policy_texture, pixel, 0);
        var reflectance = clamp(policy.b, 0.02, 0.80);
        
        if (policy.r < 0.5 && policy.b > 0.822) {

            let anatomy = clamp((policy.b - 0.83) / 0.17, 0.0, 1.0);
            reflectance = 0.64 + 0.19 * anatomy;
        } else if (policy.r < 0.5 && policy.b > 0.804) {
            reflectance = 0.40; 
        }

        let irradiance = clamp(sqrt(visible * 1.55), 0.08, 1.38);
        let photographic_detail = clamp(visible / (visible + 0.55), 0.0, 1.0);
        reflected = reflectance * irradiance * (0.82 + 0.30 * photographic_detail);
    }

    let exposure = max(reflected * 1.28 - 0.026, 0.0);
    let film = clamp(exposure * (1.0 + exposure * 0.42)
        / (exposure * (1.0 + exposure * 0.42) + 0.27), 0.0, 1.0);
    let gamma = max(settings.color.x, 0.05);
    let djk_linear = pow(float3(film), float3(1.0 / gamma));
    
    return select(bool3(settings.snow_haze.w > 0.5), djk_linear * 2.0, djk_linear);
}

static const float THERMAL_SKY_HEAT = 0.03;
static const float THERMAL_AIR_HEAT = 0.11;
static const float THERMAL_PROP_HEAT = 0.19; 
static const uint THERMAL_CLASS_WORLD = 0u;
static const uint THERMAL_CLASS_PROP = 1u;
static const uint THERMAL_CLASS_BODY = 2u;

struct ThermalTap {
    float depth;
    float lum;
    float heat;
    float warm;
    uint class_id;
};

uint thermal_class(float4 policy) {

    if (policy.r < 0.5 && policy.b > 0.822) { return THERMAL_CLASS_BODY; }
    if (policy.r < 0.5 && policy.b > 0.804) { return THERMAL_CLASS_PROP; }
    return THERMAL_CLASS_WORLD;
}

float thermal_body_heat(float policy_b) {
    let distance = 1.0 - clamp((policy_b - 0.83) / 0.17, 0.0, 1.0);
    let alpha = min(distance + 0.125 * sin(settings.camera_pos_time.w * 3.14159265), 1.0);
    return 0.875 - 0.625 * alpha * alpha;
}

float thermal_air_fade(float depth) {
    return 0.78 * (1.0 - exp(-depth / 2600.0));
}

float thermal_emitter(float lum) {
    return smoothstep(2.2, 7.0, lum);
}

ThermalTap thermal_tap(int2 pixel) {
    let dims = int2(djk_dimensions(linear_depth_texture));
    let p = clamp(pixel, int2(0), dims - int2(1));
    var djk_out : ThermalTap = {};
    djk_out.depth = djk_load(linear_depth_texture, p, 0).x;
    let uv = (float2(p) + float2(0.5)) / float2(dims);
    djk_out.lum = luminance(max(scene_texture.SampleLevel(scene_sampler, uv, 0.0).rgb, float3(0.0)));
    let emitter = thermal_emitter(djk_out.lum);
    if (!valid_depth(djk_out.depth)) {

        djk_out.heat = lerp(THERMAL_SKY_HEAT, 1.0, emitter);
        djk_out.warm = emitter;
        djk_out.class_id = THERMAL_CLASS_WORLD;
        return djk_out;
    }
    let policy = djk_load(reflection_policy_texture, p, 0);
    djk_out.class_id = thermal_class(policy);
    var heat = clamp(policy.b, 0.0, 0.8);
    var fade = thermal_air_fade(djk_out.depth);
    var warm = 0.0;
    if (djk_out.class_id == THERMAL_CLASS_BODY) {
        heat = thermal_body_heat(policy.b);
        
        fade *= 0.5;
        
        warm = (1.0 - fade) * clamp((heat - 0.25) / 0.625, 0.0, 1.0);
    } else if (djk_out.class_id == THERMAL_CLASS_PROP) {
        heat = THERMAL_PROP_HEAT;
    }
    heat = lerp(heat, THERMAL_AIR_HEAT, fade);
    djk_out.heat = lerp(heat, 1.0, emitter);
    djk_out.warm = max(warm, emitter);
    return djk_out;
}

float thermal_saber_heat(float2 uv, float depth) {
    let count = uint(settings.cloud_foreground.x);
    let pixel = uv * max(settings.aa.yz, float2(1.0));
    var heat = 0.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let segment = settings.cloud_blades[i * 2u];
        let extent = settings.cloud_blades[i * 2u + 1u];
        
        if (valid_depth(depth) && depth < extent.y - 4.0) {
            continue;
        }
        let along = segment.zw - segment.xy;
        let h = clamp(dot(pixel - segment.xy, along) / max(dot(along, along), 1.0e-4), 0.0, 1.0);
        let distance_px = length(pixel - (segment.xy + along * h));
        let core = 1.0 - smoothstep(extent.x * 0.22, extent.x * 0.45, distance_px);
        let glow = 1.0 - smoothstep(extent.x * 0.3, extent.x * 1.8, distance_px);
        heat = max(heat, max(core, glow * glow * 0.75));
    }
    return heat;
}

float2 thermal_glow_heat(float2 uv) {
    if (settings.color.z < 0.5) {
        return float2(0.0);
    }
    let djk_half = luminance(bloom_half_texture.SampleLevel(scene_sampler, uv, 0.0).rgb);
    let wide = luminance(bloom_quarter_texture.SampleLevel(scene_sampler, uv, 0.0).rgb * 0.6
        + bloom_eighth_texture.SampleLevel(scene_sampler, uv, 0.0).rgb * 0.4);

    return float2(smoothstep(0.015, 0.22, djk_half), smoothstep(0.008, 0.22, wide));
}

float thermal_lattice(int3 c) {
    let h = pcg_hash(uint(c.x) * 73856093u ^ uint(c.y) * 19349663u ^ uint(c.z) * 83492791u);
    return float(h) * (1.0 / 4294967295.0);
}

float thermal_value_noise(float3 p) {
    let cell = floor(p);
    let f = p - cell;
    let u = f * f * (float3(3.0) - 2.0 * f);
    let c = int3(cell);
    let x00 = lerp(thermal_lattice(c), thermal_lattice(c + int3(1, 0, 0)), u.x);
    let x10 = lerp(thermal_lattice(c + int3(0, 1, 0)), thermal_lattice(c + int3(1, 1, 0)), u.x);
    let x01 = lerp(thermal_lattice(c + int3(0, 0, 1)), thermal_lattice(c + int3(1, 0, 1)), u.x);
    let x11 = lerp(thermal_lattice(c + int3(0, 1, 1)), thermal_lattice(c + int3(1, 1, 1)), u.x);
    return lerp(lerp(x00, x10, u.y), lerp(x01, x11, u.y), u.z);
}

float thermal_heat(float2 uv, int2 pixel) {
    let scale = max(settings.aa.z / 1080.0, 0.5);
    let centre = thermal_tap(pixel);

    let r = int(max(round(scale), 1.0));
    var heat = (centre.heat * 2.0
        + thermal_tap(pixel + int2(-r, -r)).heat
        + thermal_tap(pixel + int2(r, -r)).heat
        + thermal_tap(pixel + int2(-r, r)).heat
        + thermal_tap(pixel + int2(r, r)).heat) / 6.0;

    var ring_weight = 0.0;
    var warm_weight = 0.0;
    var warm_heat = 0.0;
    var light_sum = centre.lum;
    var light_weight = 1.0;
    for (var i = 0u; i < 12u; i = i + 1u) {
        let outer = i >= 6u;
        let angle = float(i) * 1.0471976 + select(outer, 0.5235988, 0.0);
        let radius = select(outer, 12.0, 5.0) * scale;
        let offset = int2(round(float2(cos(angle), sin(angle)) * radius));
        let tap = thermal_tap(pixel + offset);
        let w = select(outer, 0.6, 1.0);
        ring_weight += w;
        warm_weight += tap.warm * w;
        warm_heat += tap.warm * tap.heat * w;
        if (tap.class_id == THERMAL_CLASS_WORLD && valid_depth(tap.depth)
            && abs(tap.depth - centre.depth) < centre.depth * 0.06 + 4.0) {
            light_sum += tap.lum;
            light_weight += 1.0;
        }
    }

    if (valid_depth(centre.depth) && centre.class_id == THERMAL_CLASS_WORLD) {
        let contrast = 1.0 - thermal_air_fade(centre.depth);
        let normal = surface_normal(pixel);
        let toward_sun = -normalize(settings.cloud_sun_direction.xyz);
        let sun = clamp(settings.cloud_sun_direction.w / 250.0, 0.0, 1.0)
            * clamp(dot(normal, toward_sun), 0.0, 1.0)
            * step(0.02, toward_sun.y);
        
        let lighting = light_sum / light_weight;
        let world = world_position(uv, centre.depth);
        let soak = thermal_value_noise(world / 220.0) * 0.7
            + thermal_value_noise(world / 60.0) * 0.3 - 0.5;
        let detail = 0.07 * sun
            + 0.11 * (lighting / (lighting + 0.6))
            + 0.025 * normal.y
            + 0.09 * soak;
        heat += detail * contrast;
    }

    if (warm_weight > 0.0 && centre.class_id != THERMAL_CLASS_BODY) {
        let halo_heat = warm_heat / warm_weight * 0.85;
        let coverage = warm_weight / ring_weight;
        heat = max(heat, lerp(heat, halo_heat, pow(coverage, 0.75) * 0.85));
    }

    let glow = thermal_glow_heat(uv);
    heat = max(heat, lerp(heat, 0.78, glow.y * 0.8));
    heat = max(heat, lerp(heat, 1.0, glow.x));
    heat = max(heat, lerp(heat, 1.0, thermal_saber_heat(uv, centre.depth)));

    if (settings.exposure_controls.w > 1.5) {
        heat = 0.96 + 0.04 * heat;
    } else if (settings.exposure_controls.w > 0.5) {
        heat = 0.045 + heat * 0.15;
    }
    return clamp(heat, 0.0, 1.0);
}

float3 thermal_ramp9(float t, float3 stops[9]) {
    var s = stops;
    let x = clamp(t, 0.0, 1.0) * 8.0;
    let i = min(uint(x), 7u);
    return lerp(s[i], s[i + 1u], x - float(i));
}

float3 thermal_palette(float heat, uint mode) {
    let t = clamp(heat, 0.0, 1.0);
    if (mode == 2u) { return float3(pow(t, 0.85)); } 
    if (mode == 3u) { return float3(1.0 - pow(t, 0.85)); } 
    if (mode == 4u) { 
        let stops : float3[9] = {float3(0.00, 0.00, 0.04), float3(0.10, 0.02, 0.28),
            float3(0.33, 0.02, 0.50), float3(0.60, 0.04, 0.50),
            float3(0.84, 0.18, 0.30), float3(0.96, 0.42, 0.08),
            float3(1.00, 0.66, 0.06), float3(1.00, 0.86, 0.36),
            float3(1.00, 1.00, 0.92)};
        return thermal_ramp9(t, stops);
    }

    let stops : float3[9] = {float3(0.02, 0.00, 0.10), float3(0.05, 0.03, 0.38),
        float3(0.05, 0.20, 0.80), float3(0.00, 0.55, 0.90),
        float3(0.05, 0.80, 0.45), float3(0.70, 0.92, 0.10),
        float3(1.00, 0.75, 0.00), float3(1.00, 0.25, 0.02),
        float3(1.00, 0.95, 0.85)};
    return thermal_ramp9(t, stops);
}

float3 thermal_srgb_decode(float3 c) {
    let v = clamp(c, float3(0.0), float3(1.0));
    return select(v <= float3(0.04045), v / 12.92, pow((v + float3(0.055)) / 1.055, float3(2.4)));
}

float3 thermal_post_color(float2 uv, float2 position) {
    let mode = uint(round(settings.exposure_controls.z));
    let viewport = max(settings.aa.yz, float2(1.0));
    let scale = max(viewport.y / 1080.0, 0.5);
    let dims = int2(djk_dimensions(linear_depth_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    var heat = thermal_heat(uv, pixel);
    let gamma = max(settings.color.x, 0.05);
    if (mode == 5u) {
        return pow(thermal_srgb_decode(float3(heat)), float3(1.0 / gamma));
    }

    let cell = uint2(position / max(round(scale), 1.0));
    let sensor_frame = uint(floor(max(settings.camera_pos_time.w, 0.0) * 30.0));
    heat += (grain_hash(cell, sensor_frame, 0x5bd1e995u) - 0.5) * 0.022;
    heat += (grain_hash(uint2(cell.x, 0u), 0u, 0x27d4eb2fu) - 0.5) * 0.010;
    var rgb = thermal_palette(heat, mode);

    if (mode == 1u || mode == 4u) {
        
        let row = uint(position.y) / uint(max(round(scale), 1.0));
        rgb *= select((row & 1u) == 1u, 0.9, 1.0);
        let band = frac(uv.y - settings.camera_pos_time.w * 0.11) - 0.5;
        rgb *= 1.0 + 0.07 * exp(-band * band * 180.0);
    }
    let from_centre = (uv - float2(0.5)) * float2(viewport.x / viewport.y, 1.0);
    rgb *= 1.0 - 0.5 * smoothstep(0.55, 1.05, length(from_centre));
    return pow(thermal_srgb_decode(rgb), float3(1.0 / gamma));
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

#if DJK_RT_REGIONAL
#include "rt_taa_regional.slang"
#endif
