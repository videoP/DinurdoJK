// Main post pass and clouds. Ported from WGSL;
// edit this file. Loaded by renderer/screen_slang.rs.
#define DJK_NO_WEATHER_MELT
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/interface__PostSettings_cdb61edf0611.slang"

struct VertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
};

struct TaaResolve {
    float3 color;
    float history_confidence;
};

struct BloomLevels {
    float3 djk_half;
    float3 quarter;
    float3 eighth;
    float halation_half;
    float halation_quarter;
};

struct SsrBilateralTap {
    float4 value;
    float weight;
};

struct TaaFragmentOut {
    [[vk::location(0)]] float4 display : TEXCOORD0;
    [[vk::location(1)]] float4 history : TEXCOORD1;
};

struct ThermalTap {
    float depth;
    float lum;
    float heat;
    float warm;
    uint class_id;
};

struct WeatherField {
    float exposure;
    float flat_area;
    float basin;
};

struct WeatherPuddle {
    float coverage;
    float depth;
    float damp;
};
#include "djk_shared/screen__djk_make_TaaResolve_8a0acfa20b82.slang"

[[vk::binding(0, 0)]] Texture2D<float4> scene_texture : register(t0, space0);

[[vk::binding(1, 0)]] SamplerState scene_sampler : register(s1, space0);

[[vk::binding(2, 0)]] ConstantBuffer<PostSettings> settings : register(b2, space0);

[[vk::binding(3, 0)]] Texture2D<float4> linear_depth_texture : register(t3, space0);

[[vk::binding(4, 0)]] Texture2D<float4> history_texture : register(t4, space0);

[[vk::binding(5, 0)]] StructuredBuffer<float4> integrated_fog : register(t5, space0);

uint djk_length_integrated_fog() { uint n, stride; integrated_fog.GetDimensions(n,stride); return n; }

[[vk::binding(6, 0)]] Texture2D<float4> bloom_half_texture : register(t6, space0);

[[vk::binding(7, 0)]] Texture2D<float4> bloom_quarter_texture : register(t7, space0);

[[vk::binding(8, 0)]] Texture2D<float4> bloom_eighth_texture : register(t8, space0);

[[vk::binding(9, 0)]] Texture3D<float4> color_lut_texture : register(t9, space0);

[[vk::binding(10, 0)]] SamplerState color_lut_sampler : register(s10, space0);

[[vk::binding(11, 0)]] Texture2D<float4> ssao_history_texture : register(t11, space0);

[[vk::binding(12, 0)]] Texture2D<float4> ssr_history_texture : register(t12, space0);

[[vk::binding(13, 0)]] Texture2D<float4> ssr_depth_texture : register(t13, space0);

[[vk::binding(14, 0)]] Texture2D<float4> dof_horizontal_texture : register(t14, space0);

[[vk::binding(18, 0)]] Texture2D<float4> rain_occlusion_height : register(t18, space0);

[[vk::binding(19, 0)]] Texture2D<float4> rain_haze_mask : register(t19, space0);

[[vk::binding(21, 0)]] Texture2D<float4> taa_motion_vectors : register(t21, space0);

[[vk::binding(22, 0)]] Texture2D<float> taa_depth : register(t22, space0);

[[vk::binding(23, 0)]] Texture2D<float4> reflection_policy_texture : register(t23, space0);

[[vk::binding(24, 0)]] StructuredBuffer<AutoExposureState> auto_exposure_state : register(t24, space0);

uint djk_length_auto_exposure_state() { uint n, stride; auto_exposure_state.GetDimensions(n,stride); return n; }

[[vk::binding(25, 0)]] Texture2D<float4> ssr_visibility_texture : register(t25, space0);

[[vk::binding(27, 0)]] Texture2D<float4> jk2_gamma_lut : register(t27, space0);

[[vk::binding(29, 0)]] Texture3D<float4> ponlai_grade_lut : register(t29, space0);

static const uint FROXEL_X = 80u;

static const uint FROXEL_Y = 45u;

static const uint FROXEL_Z = 48u;

static const float FROXEL_NEAR = 4.0;

static const float FROXEL_FAR = 16384.0;

static const float LOOK_EXPOSURE = 0.9;

static const float LOOK_CONTRAST = 1.25;

static const float LOOK_SATURATION = 1.0;

static const float MIDDLE_GRAY = 0.18;

static const float COLOR_LUT_SIZE = 33.0;

static const float TAA_DEFAULT_HISTORY_BLEND_RATE = 0.1;

static const float TAA_MIN_HISTORY_BLEND_RATE = 0.015;

static const int CONTACT_SHADOW_STEPS = 16;

static const float CONTACT_SHADOW_LENGTH = 10.0;

static const float CONTACT_SHADOW_THICKNESS = 3.2;

static const float CONTACT_SHADOW_MIN_HEIGHT = 1.5;

static const float CONTACT_SHADOW_STRENGTH = 0.5;

static float contact_shadow_reason = (float)0;

static const float SSR_ADDITIVE_SHARE = 0.55;

static const float PRECIPITATION_HAZE_HEIGHT = 1200.0;

#ifndef DJK_POST_FEATURES
#define DJK_POST_FEATURES 0xffffffffu
#endif
static const uint POST_FEATURES = DJK_POST_FEATURES;

static const uint POST_FEATURE_FXAA = 1u;

static const uint POST_FEATURE_MOTION_BLUR = 2u;

static const uint POST_FEATURE_DOF = 4u;

static const uint POST_FEATURE_DEPTH_EFFECTS = 8u;

static const uint POST_FEATURE_WEATHER_AIR = 32u;

static const uint POST_FEATURE_BLOOM = 64u;

static const uint POST_FEATURE_HALATION = 128u;

static const uint POST_FEATURE_NIGHT = 256u;

static const uint POST_FEATURE_REFLECTION_DEBUG = 1024u;

static const float THERMAL_SKY_HEAT = 0.03;

static const float THERMAL_AIR_HEAT = 0.11;

static const float THERMAL_PROP_HEAT = 0.19;

static const uint THERMAL_CLASS_WORLD = 0u;

static const uint THERMAL_CLASS_PROP = 1u;

static const uint THERMAL_CLASS_BODY = 2u;

static const float WEATHER_NO_COVER = -1.0e19;

static const float WEATHER_SHELTER_GAIN = 2.0;

float3 output_dither_srgb8(float3 color, float2 pixel_position);

float3 output_gamma_color(float3 djk_linear, float gamma);

float3 post_overbright_gain(float3 color);

float luminance(float3 c);

float3 aces_fitted(float3 x);

float3 scene(float2 uv);

float bw_display_luminance(float3 c);

float3 bw_display_grade(float3 radiance, float exposure);

float3 bw_agx_contrast(float3 x);

float3 bw_agx(float3 color);

float3 ninja_demo_film(float3 color);

float3 ponlai_grade_desaturate(float3 rgb);

float3 ponlai_frame_grade(float3 input);

float3 display_mapping(float3 color);

float3 native_night_readability(float3 color, float depth);

float3 native_night_scene(float3 color, float2 uv);

float3 display_scene(float2 uv);

float3 purple_fringe_color(float2 uv, float3 color);

float3 apply_rain_grade(float3 color, float amount);

float3 apply_color_lut(float3 color);

uint pcg_hash(uint input);

float grain_hash(uint2 cell, uint frame, uint salt);

float3 film_grain(float3 color, float2 uv);

float depth_at_pixel(int2 pixel);

float depth_at_uv(float2 uv);

bool valid_depth(float depth);

float3 world_ray(float2 uv);

float3 world_position(float2 uv, float depth);

float srgb_to_linear_channel(float c);

float3 srgb_to_linear(float3 color);

float openjk_fog_texel_alpha(float texel_x);

float openjk_global_fog_alpha(float forward_normalized);

uint policy_bits(int2 pixel);

bool ssr_receiver_at_pixel(int2 pixel);

float legacy_global_fog_amount(float2 position);

float3 camera_motion_blur(float2 uv, float3 color, float depth);

float dof_radius_px(float depth);

float3 dof_vertical_resolve(Texture2D<float4> gathered_0, SamplerState sampler_0, float2 uv_0, float3 color_0, float radius_0, float quality_0, float viewport_height_0);

float3 depth_of_field(float2 uv, float3 color, float depth);

float3 surface_normal(int2 pixel);

float taa_rcp(float x);

float taa_max3(float3 x);

float3 taa_tonemap(float3 color);

float3 taa_reverse_tonemap(float3 color);

float3 taa_rgb_to_ycocg(float3 rgb);

float3 taa_ycocg_to_rgb(float3 ycocg);

float3 taa_clip_towards_aabb_center(float3 history_color, float3 current_color, float3 aabb_min, float3 aabb_max);

int2 taa_pixel_from_uv(float2 uv, uint2 dims);

float3 taa_sample_current_nearest(float2 uv);

float3 taa_sample_history_linear(float u, float v);

float taa_depth_nearest(float2 uv);

float2 taa_motion_nearest(float2 uv);

float taa_history_confidence_nearest(float2 uv);

TaaResolve taa_resolve_bevy(float2 uv);

float3 taa_display_color(float3 color);

float3 fxaa_color(float2 uv, float2 texel);

BloomLevels bloom_levels(float2 uv);

float3 bloom_color(BloomLevels levels);

float halation_red_levels(BloomLevels levels);

float halation_red(float2 uv);

float3 apply_film_halation(float3 color, float red_return);

float ssao_factor(int2 pixel, float centre_depth);

float contact_shadow_noise(int2 pixel);

float3 contact_shadow_normal(int2 pixel, float3 p0, float d0);

float3 contact_shadow_debug_color(float factor);

float contact_shadow_factor(int2 pixel, float3 world, float centre_depth);

float post_puddle_amount(float3 world, float normal_y);

float3 finalize_puddle_film(float3 color, float3 world, float puddle);

float resolved_scene_radial_depth(int2 pixel);

bool bsp_frontmost_at_pixel(int2 pixel);

SsrBilateralTap ssr_bilateral_tap(int2 history_pixel, float bilinear_weight, float centre_depth);

uint ssr_debug_mode();

float2 ssr_history_coord(int2 pixel);

float4 ssr_raw_history(int2 pixel);

float3 temporal_ssr_color(int2 pixel, float centre_depth, float3 color, float puddle);

float3 reflection_debug_color(int2 pixel, float centre_depth, float3 _base);

float4 froxel_value(uint x, uint y, uint z);

float4 sample_integrated_fog(float2 uv, float depth);

float3 apply_volumetric_fog(float3 color, float2 uv, float depth);

float3 apply_sky_volumetric_fog(float3 color, float2 uv);

float void_water_distance(float3 ray);

float3 apply_void_atmosphere(float3 color, float2 uv);

float2 precipitation_haze_field(float2 uv);

float precipitation_travel(float depth, float ray_y, float start);

float3 apply_precipitation_haze(float3 color, float2 uv, float depth, float ray_y);

float3 apply_legacy_weather_air(float3 color_in, float2 uv, float depth);

bool post_feature(uint bit);

int2 post_depth_pixel(float2 uv);

float3 post_exposed_display(float3 input_color);

float3 post_vignette(float3 input_color, float2 uv);

float4 full_post_common(VertexOut input);

TaaFragmentOut taa_post_common(VertexOut input);

float3 nir_photo_color(float2 uv);

uint thermal_class(float4 policy);

float thermal_body_heat(float policy_b);

float thermal_air_fade(float depth);

float thermal_emitter(float lum);

ThermalTap thermal_tap(int2 pixel);

float thermal_saber_heat(float2 uv, float depth);

float2 thermal_glow_heat(float2 uv);

float thermal_lattice(int3 c);

float thermal_value_noise(float3 p);

float thermal_heat(float2 uv, int2 pixel);

float3 thermal_ramp9(float t, float3 stops[9]);

float3 thermal_palette(float heat, uint mode);

float3 thermal_srgb_decode(float3 c);

float3 thermal_post_color(float2 uv, float2 position);

float weather_hash12(float2 p);

float weather_value_noise(float2 p);

float weather_relief(float2 world_xz);

float weather_puddle_cluster(float2 world_xz);

WeatherField weather_default_field();

float weather_exposure_from_cover(float cover_y, float surface_y);

float4 weather_field_load(Texture2D<float4> field, int2 texel);

float weather_slope_slack(float normal_y, float texel_units);

float4 weather_shelter_load(Texture2D<float4> field, int2 texel);

float weather_shelter_window(float4 stats, float cover_y);

WeatherField weather_sample_field(Texture2D<float4> field, float3 world, float2 min_xz, float2 inverse_extent, float normal_y);

WeatherPuddle weather_puddle_shape(WeatherField field, float2 world_xz, float accumulation, float scatter_amount);


[shader("vertex")]
VertexOut vs_main(uint vertex_index : SV_VulkanVertexID) {
float2 positions[3] = {
        float2(-1.0, -3.0),
        float2(-1.0, 1.0),
        float2(3.0, 1.0)
    };
    let p = positions[vertex_index];
    VertexOut djk_out = (VertexOut)0;
    djk_out.position = float4(p, 0.0, 1.0);
    djk_out.uv = float2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return djk_out;
}


float3 output_dither_srgb8(float3 color, float2 pixel_position) {
float bayer4[16] = {
         0.0,  8.0,  2.0, 10.0,
        12.0,  4.0, 14.0,  6.0,
         3.0, 11.0,  1.0,  9.0,
        15.0,  7.0, 13.0,  5.0
    };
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
if ((settings.snow_haze.z > 1.5)) {
        
        return djk_linear;
    }
    if ((settings.snow_haze.z > 0.5 && (abs(gamma - 1.0) > 0.001 || settings.snow_haze.w > 0.5))) {
        let uv = (sqrt(clamp(djk_linear, float3(0.0), float3(1.0))) * 1023.0 + float3(0.5)) / 1024.0;
        return float3(
            textureSampleLevel(jk2_gamma_lut, color_lut_sampler, float2(uv.r, 0.5), 0.0).r,
            textureSampleLevel(jk2_gamma_lut, color_lut_sampler, float2(uv.g, 0.5), 0.0).r,
            textureSampleLevel(jk2_gamma_lut, color_lut_sampler, float2(uv.b, 0.5), 0.0).r
        );
    }
    return pow(max(djk_linear, float3(0.0)), float3(1.0 / gamma));
}


float3 post_overbright_gain(float3 color) {
return djk_select(color, color * 2.0,
                  settings.snow_haze.w > 0.5 && settings.snow_haze.z < 0.5);
}


float luminance(float3 c) {
return dot(c, float3(0.2126, 0.7152, 0.0722));
}
#include "djk_shared/helpers__aces_fitted_0f9172991374.slang"


bool valid_depth(float depth) {
return depth > 0.0 && depth < 999999.0;
}


float3 world_ray(float2 uv) {
let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var world_far = mul(ndc, settings.inv_view_proj);
    world_far = world_far / max(abs(world_far.w), 1e-6);
    return normalize(world_far.xyz - settings.camera_pos_time.xyz);
}


float3 world_position(float2 uv, float depth) {
return settings.camera_pos_time.xyz + world_ray(uv) * depth;
}


float srgb_to_linear_channel(float c) {
let value = djk_select(clamp(c, 0.0, 1.0), max(c, 0.0), settings.color.y > 2.0);
    return djk_select(
        pow((value + 0.055) / 1.055, 2.4),
        value / 12.92,
        value <= 0.04045
    );
}


float3 srgb_to_linear(float3 color) {
return float3(
        srgb_to_linear_channel(color.r),
        srgb_to_linear_channel(color.g),
        srgb_to_linear_channel(color.b)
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
let dims = textureDimensions(reflection_policy_texture);
    let maximum = int2(int(dims.x) - 1, int(dims.y) - 1);
    let policy = textureLoad(
        reflection_policy_texture,
        clamp(pixel, int2(0), maximum),
        0
    );
    return uint(round(clamp(policy.a, 0.0, 1.0) * 3.0));
}


bool ssr_receiver_at_pixel(int2 pixel) {
let dims = textureDimensions(reflection_policy_texture);
    let maximum = int2(int(dims.x) - 1, int(dims.y) - 1);
    return textureLoad(reflection_policy_texture, clamp(pixel, int2(0), maximum), 0).r >= 0.5;
}


float legacy_global_fog_amount(float2 position) {
let scale = abs(settings.taa_params.w);
    let depth_for_opaque = settings.legacy_fog.w;
    if ((scale <= 0.0 || depth_for_opaque <= 0.001)) {
        return 0.0;
    }
    let dims = textureDimensions(linear_depth_texture);
    let pixel = clamp(
        int2(position),
        int2(0),
        int2(int(dims.x) - 1, int(dims.y) - 1)
    );
    let radial_depth = depth_at_pixel(pixel);
    
    
    
    
    if ((!valid_depth(radial_depth) || (policy_bits(pixel) & 2u) == 0u)) {
        return 0.0;
    }
    let uv = (float2(pixel) + float2(0.5)) / float2(float(dims.x), float(dims.y));
    let ray = world_ray(uv);
    let camera_forward = world_ray(float2(0.5));
    
    let forward_normalized = radial_depth * max(dot(ray, camera_forward), 0.0)
        / depth_for_opaque * scale;
    if ((settings.taa_params.w < 0.0)) {
        
        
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
    if ((shutter_scale <= 0.001 || !valid_depth(depth))) {
        return color;
    }

    
    
    
    
    let world = world_position(uv, depth);
    let prev_clip = mul(float4(world, 1.0), settings.motion_prev_view_proj);
    if ((prev_clip.w <= 1e-5)) {
        return color;
    }
    let prev_ndc = prev_clip.xy / prev_clip.w;
    let prev_uv = float2(prev_ndc.x * 0.5 + 0.5, 0.5 - prev_ndc.y * 0.5);
    if ((any(prev_uv < float2(-0.10)) || any(prev_uv > float2(1.10)))) {
        return color;
    }

    let viewport = max(settings.aa.yz, float2(1.0));
    var motion_px = (prev_uv - uv) * viewport * shutter_scale;
    let length_px = length(motion_px);
    if ((length_px < 0.35)) {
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
    if ((strength <= 0.001 || !valid_depth(depth))) {
        return 0.0;
    }
    let focus = max(settings.camera_fx.z, 32.0);
    let relative_defocus = abs(depth - focus) / max(depth, 32.0);
    let max_radius = lerp(2.0, 14.0, strength);
    return smoothstep(0.015, 0.95, relative_defocus) * max_radius;
}


float3 dof_vertical_resolve(Texture2D<float4> gathered_0, SamplerState sampler_0, float2 uv_0, float3 color_0, float radius_0, float quality_0, float viewport_height_0) {
float4 center_0 = (textureSampleLevel((gathered_0), (sampler_0), (uv_0), (0.0f)));
    if (((center_0.w) < 0.5f)) {
        return color_0;
    }
    bool high_quality_0 = (bool)0;
    if ((quality_0 > 1.5f)) {
        high_quality_0 = true;
    }
    else
    {
        if ((quality_0 > 0.5f)) {
            high_quality_0 = radius_0 >= 6.0f;
        }
        else
        {
            high_quality_0 = false;
        }
    }
    float2 texel_0 = float2(0.0f, 1.0f / max(viewport_height_0, 1.0f));
    float3 blurred_0 = (float3)0;
    if ((high_quality_0)) {
        float scale_0 = radius_0 / 7.30294084548950195f;
        float2 o1_0 = float2((1.45842957496643066f * scale_0)) * texel_0;
        float2 o2_0 = float2((3.40398478507995605f * scale_0)) * texel_0;
        float2 o3_0 = float2((5.35180568695068359f * scale_0)) * texel_0;
        float2 o4_0 = float2((7.30294084548950195f * scale_0)) * texel_0;
        blurred_0 = center_0.xyz * float3(0.13357122242450714f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o1_0), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o1_0), (0.0f))).xyz) * float3(0.23330843448638916f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o2_0), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o2_0), (0.0f))).xyz) * float3(0.13592781126499176f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o3_0), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o3_0), (0.0f))).xyz) * float3(0.05138317868113518f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o4_0), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o4_0), (0.0f))).xyz) * float3(0.01259496994316578f);
    }
    else
    {
        float scale_1 = radius_0 / 3.23076915740966797f;
        float2 o1_1 = float2((1.38461542129516602f * scale_1)) * texel_0;
        float2 o2_1 = float2((3.23076915740966797f * scale_1)) * texel_0;
        blurred_0 = center_0.xyz * float3(0.22702702879905701f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o1_1), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o1_1), (0.0f))).xyz) * float3(0.31621623039245605f) + ((textureSampleLevel((gathered_0), (sampler_0), (uv_0 + o2_1), (0.0f))).xyz + (textureSampleLevel((gathered_0), (sampler_0), (uv_0 - o2_1), (0.0f))).xyz) * float3(0.07027027010917664f);
    }
    return lerp(color_0, blurred_0, float3(smoothstep(0.20000000298023224f, 1.25f, radius_0)));
}


float3 depth_of_field(float2 uv, float3 color, float depth) {
let radius = dof_radius_px(depth);
    if ((radius < 0.20)) {
        return color;
    }
    let quality = settings.camera_fx.w;
    return dof_vertical_resolve(dof_horizontal_texture, scene_sampler, uv, color, radius, quality, settings.aa.z);
}


float3 surface_normal(int2 pixel) {
let dims = textureDimensions(linear_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let d0 = depth_at_pixel(pixel);
    if ((!valid_depth(d0))) {
        return float3(0.0, 1.0, 0.0);
    }
    let uv0 = (float2(pixel) + float2(0.5)) / dims_f;
    let px = pixel + int2(1, 0);
    let py = pixel + int2(0, 1);
    let dx_depth = depth_at_pixel(px);
    let dy_depth = depth_at_pixel(py);
    if ((!valid_depth(dx_depth) || !valid_depth(dy_depth))) {
        return normalize(-world_ray(uv0));
    }
    let uvx = (float2(px) + float2(0.5)) / dims_f;
    let uvy = (float2(py) + float2(0.5)) / dims_f;
    
    
    
    let r0 = world_ray(uv0) * d0;
    let r1 = world_ray(uvx) * dx_depth;
    let r2 = world_ray(uvy) * dy_depth;
    var n = normalize(cross(r1 - r0, r2 - r0));
    if ((dot(n, -r0) < 0.0)) {
        n = -n;
    }
    return n;
}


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
    if ((ma_unit > 1.0)) {
        return p_clip + (v_clip / ma_unit);
    }
    return history_color;
}


int2 taa_pixel_from_uv(float2 uv, uint2 dims) {
let p = int2(float2(dims) * clamp(uv, float2(0.0), float2(0.99999994)));
    return clamp(p, int2(0), int2(dims) - int2(1));
}


float3 taa_sample_current_nearest(float2 uv) {
let dims = textureDimensions(scene_texture);
    var djk_sample = textureLoad(scene_texture, taa_pixel_from_uv(uv, dims), 0).rgb;
    if ((settings.taa_params.x > 0.5)) {
        djk_sample = taa_tonemap(djk_sample);
    }
    return taa_rgb_to_ycocg(djk_sample);
}


float3 taa_sample_history_linear(float u, float v) {
return textureSample(history_texture, scene_sampler, float2(u, v)).rgb;
}


float taa_depth_nearest(float2 uv) {
let dims = textureDimensions(taa_depth);
    return textureLoad(taa_depth, taa_pixel_from_uv(uv, dims), 0);
}


float2 taa_motion_nearest(float2 uv) {
let dims = textureDimensions(taa_motion_vectors);
    return textureLoad(taa_motion_vectors, taa_pixel_from_uv(uv, dims), 0).rg;
}


float taa_history_confidence_nearest(float2 uv) {
let dims = textureDimensions(history_texture);
    return textureLoad(history_texture, taa_pixel_from_uv(uv, dims), 0).a;
}


TaaResolve taa_resolve_bevy(float2 uv) {
let texture_size = float2(textureDimensions(scene_texture));
    let texel_size = 1.0 / texture_size;
    var current_color = textureLoad(
        scene_texture,
        taa_pixel_from_uv(uv, textureDimensions(scene_texture)),
        0
    ).rgb;
    if ((settings.taa_params.x > 0.5)) {
        current_color = taa_tonemap(current_color);
    }

    TaaResolve djk_out = (TaaResolve)0;

    
    
    if (any(abs(taa_motion_nearest(uv)) > float2(1.0))) {
        return djk_make_TaaResolve(current_color, 1.0);
    }

    
    
    if ((settings.scene.w <= 0.5)) {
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
    if ((d_tl > closest_depth)) {
        closest_uv = d_uv_tl;
        closest_depth = d_tl;
    }
    if ((d_tr > closest_depth)) {
        closest_uv = d_uv_tr;
        closest_depth = d_tr;
    }
    if ((d_bl > closest_depth)) {
        closest_uv = d_uv_bl;
        closest_depth = d_bl;
    }
    if ((d_br > closest_depth)) {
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
    if ((pixel_motion_vector.x < 0.01 && pixel_motion_vector.y < 0.01)) {
        history_confidence += 10.0;
    } else {
        history_confidence = 1.0;
    }

    var current_color_factor = clamp(
        1.0 / history_confidence,
        TAA_MIN_HISTORY_BLEND_RATE,
        TAA_DEFAULT_HISTORY_BLEND_RATE
    );

    if ((any(clamp(history_uv, float2(0.0), float2(1.0)) != history_uv))) {
        current_color_factor = 1.0;
        history_confidence = 1.0;
    }

    current_color = lerp(history_color, current_color, current_color_factor);
    djk_out.color = current_color;
    djk_out.history_confidence = history_confidence;
    return djk_out;
}


float3 taa_display_color(float3 color) {
if ((settings.taa_params.x > 0.5)) {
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
    if ((luma_max - luma_min < max(0.0312, luma_max * 0.125))) {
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
    if ((luma_b < luma_min || luma_b > luma_max)) {
        return rgb_a;
    }
    return rgb_b;
}


BloomLevels bloom_levels(float2 uv) {
BloomLevels levels = (BloomLevels)0;
    let djk_half = textureSample(bloom_half_texture, scene_sampler, uv);
    let quarter = textureSample(bloom_quarter_texture, scene_sampler, uv);
    levels.djk_half = djk_half.rgb;
    levels.quarter = quarter.rgb;
    levels.eighth = textureSample(bloom_eighth_texture, scene_sampler, uv).rgb;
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
let djk_half = textureSample(bloom_half_texture, scene_sampler, uv).a;
    let quarter = textureSample(bloom_quarter_texture, scene_sampler, uv).a;
    return djk_half * 0.72 + quarter * 0.28;
}


float3 apply_film_halation(float3 color, float red_return) {
let source_luma = luminance(color);
    let core_suppression = 1.0 - smoothstep(0.72, 1.20, source_luma) * 0.52;
    let halo = red_return * core_suppression;
    return color + float3(halo, halo * 0.11, halo * 0.018) * 0.40;
}


float ssao_factor(int2 pixel, float centre_depth) {
if ((!valid_depth(centre_depth))) { return 1.0; }
    let sample_value = textureLoad(ssao_history_texture, pixel, 0);
    if ((!valid_depth(sample_value.g))) { return 1.0; }
    return clamp(sample_value.r, 0.0, 1.0);
}


float contact_shadow_noise(int2 pixel) {
return frac(52.9829189 * frac(dot(float2(pixel), float2(0.06711056, 0.00583715))));
}


float3 contact_shadow_normal(int2 pixel, float3 p0, float d0) {
let dims = textureDimensions(linear_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let dl = depth_at_pixel(pixel + int2(-1, 0));
    let dr = depth_at_pixel(pixel + int2(1, 0));
    let du = depth_at_pixel(pixel + int2(0, -1));
    let dd = depth_at_pixel(pixel + int2(0, 1));
    let ok_l = valid_depth(dl);
    let ok_r = valid_depth(dr);
    let ok_u = valid_depth(du);
    let ok_d = valid_depth(dd);
    if ((!(ok_l || ok_r) || !(ok_u || ok_d))) {
        return normalize(settings.camera_pos_time.xyz - p0);
    }
    let use_left = ok_l && (!ok_r || abs(dl - d0) < abs(dr - d0));
    let use_up = ok_u && (!ok_d || abs(du - d0) < abs(dd - d0));
    let px = djk_select(pixel + int2(1, 0), pixel + int2(-1, 0), use_left);
    let py = djk_select(pixel + int2(0, 1), pixel + int2(0, -1), use_up);
    
    
    let r0 = world_ray((float2(pixel) + float2(0.5)) / dims_f) * d0;
    let rel_x = world_ray((float2(px) + float2(0.5)) / dims_f) * djk_select(dr, dl, use_left);
    let rel_y = world_ray((float2(py) + float2(0.5)) / dims_f) * djk_select(dd, du, use_up);
    let tx = djk_select(rel_x - r0, r0 - rel_x, use_left);
    let ty = djk_select(rel_y - r0, r0 - rel_y, use_up);
    var n = normalize(cross(tx, ty));
    if ((dot(n, -r0) < 0.0)) {
        n = -n;
    }
    return n;
}


float3 contact_shadow_debug_color(float factor) {
let r = contact_shadow_reason;
    if ((r > 3.5)) { return float3(1.0, 0.0, 0.0); }
    if ((r > 2.5)) { return float3(1.0, 1.0, 0.0); }
    if ((r > 1.5)) { return float3(0.0, 0.2, 1.0); }
    if ((r > 0.5)) { return float3(1.0, 0.0, 1.0); }
    return float3(factor);
}


float contact_shadow_factor(int2 pixel, float3 world, float centre_depth) {
contact_shadow_reason = 0.0;
    if ((settings.scene.x <= 0.5 || !valid_depth(centre_depth))) {
        contact_shadow_reason = 1.0;
        return 1.0;
    }
    let camera = settings.camera_pos_time.xyz;
    
    let toward_sun = -normalize(settings.cloud_sun_direction.xyz);
    let n = contact_shadow_normal(pixel, world, centre_depth);
    
    
    let facing = smoothstep(0.02, 0.30, dot(n, toward_sun));
    if ((facing <= 0.0)) {
        contact_shadow_reason = 2.0;
        return 1.0;
    }

    
    
    let p0 = world + n * (1.0 + centre_depth * 0.001);
    var p1 = p0 + toward_sun * CONTACT_SHADOW_LENGTH;
    let c0 = mul(float4(p0, 1.0), settings.view_proj);
    if ((c0.w <= 1.0)) {
        contact_shadow_reason = 3.0;
        return 1.0;
    }
    var c1 = mul(float4(p1, 1.0), settings.view_proj);
    if ((c1.w < 1.0)) {
        p1 = lerp(p0, p1, (c0.w - 1.0) / (c0.w - c1.w));
        c1 = mul(float4(p1, 1.0), settings.view_proj);
    }
    let ndc0 = c0.xy / c0.w;
    let ndc1 = c1.xy / c1.w;
    let inv_w0 = 1.0 / c0.w;
    let inv_w1 = 1.0 / max(c1.w, 1.0e-3);

    
    
    let delta = ndc1 - ndc0;
    let safe_delta = djk_select(delta, float2(1.0e-6), abs(delta) < float2(1.0e-6));
    let edge = djk_select(float2(-1.0), float2(1.0), safe_delta > float2(0.0));
    let to_edge = (edge - ndc0) / safe_delta;
    let s_end = clamp(min(to_edge.x, to_edge.y), 0.0, 1.0);

    let dims = textureDimensions(linear_depth_texture);
    let dims_f = float2(float(dims.x), float(dims.y));
    let length_px = length(delta * 0.5 * dims_f) * s_end;
    if ((length_px < 2.0)) {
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
    for (int i = 0; i < steps; i = i + 1) {
        let s = (float(i) + jitter) * step_s;
        let ndc = lerp(ndc0, ndc1, s);
        let uv = float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        let surface = depth_at_uv(uv);
        if ((!valid_depth(surface))) {
            continue; 
        }
        let ray_world = lerp(a0, a1, s) / lerp(inv_w0, inv_w1, s);
        let to_ray = ray_world - camera;
        let ray_depth = length(to_ray);
        let penetration = ray_depth - surface;
        if ((penetration <= 0.0 || penetration >= thickness)) {
            continue; 
        }
        
        
        
        let sample_world = camera + world_ray(uv) * surface;
        if ((dot(n, sample_world - world) < min_height)) {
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
    if ((accumulation <= 0.001 || normal_y < 0.75
        || settings.rain_occlusion.z <= 0.0 || settings.rain_occlusion.w <= 0.0)) {
        return 0.0;
    }
    let field = weather_sample_field(
        rain_occlusion_height,
        world,
        settings.rain_occlusion.xy,
        settings.rain_occlusion.zw,
        normal_y
    );
    if ((field.exposure <= 0.001)) {
        return 0.0;
    }
    let shape = weather_puddle_shape(field, world.xz, accumulation, settings.weather_look.x);
    return shape.coverage * field.exposure * smoothstep(0.75, 0.95, normal_y);
}


float3 finalize_puddle_film(float3 color, float3 world, float puddle) {
let water = smoothstep(0.04, 0.78, puddle);
    if ((water <= 0.001)) {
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
let dims = textureDimensions(ssr_visibility_texture);
    let maximum = int2(int(dims.x) - 1, int(dims.y) - 1);
    let clamped_pixel = clamp(pixel, int2(0), maximum);
    let device_depth = textureLoad(ssr_visibility_texture, clamped_pixel, 0).x;
    if ((device_depth <= 0.0)) {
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
    if ((abs(world.w) <= 1.0e-6)) {
        return 1.0e30;
    }
    world = world / world.w;
    return distance(world.xyz, settings.camera_pos_time.xyz);
}


bool bsp_frontmost_at_pixel(int2 pixel) {
let bsp_depth = depth_at_pixel(pixel);
    if ((!valid_depth(bsp_depth))) {
        return false;
    }
    let scene_depth = resolved_scene_radial_depth(pixel);
    if ((!valid_depth(scene_depth))) {
        return false;
    }

    
    
    
    
    
    
    let tolerance = max(2.0, bsp_depth * 0.002);
    return scene_depth + tolerance >= bsp_depth;
}


SsrBilateralTap ssr_bilateral_tap(int2 history_pixel, float bilinear_weight, float centre_depth) {
let dims = textureDimensions(ssr_history_texture);
    let max_pixel = int2(int(dims.x) - 1, int(dims.y) - 1);
    let pixel = clamp(history_pixel, int2(0), max_pixel);
    let reflection = textureLoad(ssr_history_texture, pixel, 0);
    let sample_depth = textureLoad(ssr_depth_texture, pixel, 0).x;

    SsrBilateralTap result = (SsrBilateralTap)0;
    result.value = float4(0.0);
    result.weight = 0.0;
    if ((!valid_depth(sample_depth))) {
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


uint ssr_debug_mode() {
let mode = uint(max(settings.scene.z - 1.0, 0.0) + 0.5);
    
    
    
    if ((mode == 6u || mode == 8u || mode > 9u)) {
        return 0u;
    }
    return mode;
}


float2 ssr_history_coord(int2 pixel) {
let full_viewport = max(settings.aa.yz, float2(1.0));
    let uv = (float2(pixel) + float2(0.5)) / full_viewport;
    let history_dims_u = textureDimensions(ssr_history_texture);
    return uv * float2(float(history_dims_u.x), float(history_dims_u.y)) - float2(0.5);
}


float4 ssr_raw_history(int2 pixel) {
let dims = textureDimensions(ssr_history_texture);
    let maximum = int2(int(dims.x) - 1, int(dims.y) - 1);
    let coord = int2(round(ssr_history_coord(pixel)));
    return textureLoad(ssr_history_texture, clamp(coord, int2(0), maximum), 0);
}


float3 temporal_ssr_color(int2 pixel, float centre_depth, float3 color, float puddle) {
let debug_mode = ssr_debug_mode();
    
    
    let miss = djk_select(color, float3(0.0), debug_mode != 0u);
    if ((settings.scene.z <= 0.5 || !valid_depth(centre_depth))) {
        return miss;
    }

    
    
    
    if ((debug_mode == 3u || debug_mode == 7u || debug_mode == 9u)) {
        return max(ssr_raw_history(pixel).rgb, float3(0.0));
    }
    if ((debug_mode == 5u)) {
        
        
        
        
        
        
        
        let dims = textureDimensions(ssr_depth_texture);
        let maximum = int2(int(dims.x) - 1, int(dims.y) - 1);
        let coord = clamp(int2(round(ssr_history_coord(pixel))), int2(0), maximum);
        let stored = textureLoad(ssr_depth_texture, coord, 0).x;
        if ((stored <= 0.0)) {
            return float3(1.0, 0.0, 0.0);
        }
        
        
        
        return float3(0.0, 1.0, 0.0);
    }
    if ((debug_mode == 4u)) {
        
        
        
        if ((!ssr_receiver_at_pixel(pixel))) {
            return float3(1.0, 0.0, 0.0);
        }
        if ((!bsp_frontmost_at_pixel(pixel))) {
            return float3(0.0, 0.0, 1.0);
        }
        return float3(0.0, 1.0, 0.0);
    }

    
    
    
    
    
    if ((!ssr_receiver_at_pixel(pixel) || !bsp_frontmost_at_pixel(pixel))) {
        return miss;
    }

    let full_viewport = max(settings.aa.yz, float2(1.0));
    let uv = (float2(pixel) + float2(0.5)) / full_viewport;
    let history_dims_u = textureDimensions(ssr_history_texture);
    let history_dims = float2(float(history_dims_u.x), float(history_dims_u.y));
    let history_coord = uv * history_dims - float2(0.5);
    let base = int2(floor(history_coord));
    let f = frac(history_coord);

    SsrBilateralTap taps[4] = {
        ssr_bilateral_tap(base, (1.0 - f.x) * (1.0 - f.y), centre_depth),
        ssr_bilateral_tap(base + int2(1, 0), f.x * (1.0 - f.y), centre_depth),
        ssr_bilateral_tap(base + int2(0, 1), (1.0 - f.x) * f.y, centre_depth),
        ssr_bilateral_tap(base + int2(1, 1), f.x * f.y, centre_depth)
    };

    var accumulated = float4(0.0);
    var total_weight = 0.0;
    for (var i = 0u; i < 4u; i = i + 1u) {
        accumulated += taps[i].value;
        total_weight += taps[i].weight;
    }
    if ((total_weight <= 1e-5)) {
        return miss;
    }

    let resolved = accumulated / total_weight;
    let water = smoothstep(0.04, 0.78, puddle);
    let reflection_weight = clamp(resolved.a, 0.0, lerp(0.60, 0.94, water));
    if ((debug_mode == 1u)) {
        return max(resolved.rgb, float3(0.0));
    }
    if ((debug_mode == 2u)) {
        return float3(reflection_weight);
    }
    
    
    
    
    
    
    
    
    
    
    
    
    
    
    
    
    
    
    
    
    
    
    
    return color + max(resolved.rgb, float3(0.0))
        * (reflection_weight * SSR_ADDITIVE_SHARE);
}


float3 reflection_debug_color(int2 pixel, float centre_depth, float3 _base) {
if ((!valid_depth(centre_depth) || !bsp_frontmost_at_pixel(pixel))) {
        return float3(0.0);
    }

    let dims_u = textureDimensions(reflection_policy_texture);
    let maximum = int2(int(dims_u.x) - 1, int(dims_u.y) - 1);
    let policy = textureLoad(
        reflection_policy_texture,
        clamp(pixel, int2(0), maximum),
        0
    );
    let quality = uint(settings.taa_params.z + 0.5);

    
    
    if ((quality >= 3u && policy.g >= 0.5)) {
        return float3(1.0, 0.05, 0.85);
    }

    
    
    if ((quality >= 2u && policy.r >= 0.5 && settings.scene.z > 0.5)) {
        let full_viewport = max(settings.aa.yz, float2(1.0));
        let uv = (float2(pixel) + float2(0.5)) / full_viewport;
        let history_dims_u = textureDimensions(ssr_history_texture);
        let history_dims = float2(float(history_dims_u.x), float(history_dims_u.y));
        let history_coord = uv * history_dims - float2(0.5);
        let base_pixel = int2(floor(history_coord));
        let f = frac(history_coord);
        SsrBilateralTap taps[4] = {
            ssr_bilateral_tap(base_pixel, (1.0 - f.x) * (1.0 - f.y), centre_depth),
            ssr_bilateral_tap(base_pixel + int2(1, 0), f.x * (1.0 - f.y), centre_depth),
            ssr_bilateral_tap(base_pixel + int2(0, 1), (1.0 - f.x) * f.y, centre_depth),
            ssr_bilateral_tap(base_pixel + int2(1, 1), f.x * f.y, centre_depth)
        };
        var accumulated_alpha = 0.0;
        var total_weight = 0.0;
        for (var i = 0u; i < 4u; i = i + 1u) {
            accumulated_alpha += taps[i].value.a;
            total_weight += taps[i].weight;
        }
        if ((total_weight > 1e-5 && accumulated_alpha / total_weight > 0.01)) {
            return float3(0.05, 1.0, 0.18);
        }
    }

    
    let packed_policy_bits = uint(round(clamp(policy.a, 0.0, 1.0) * 3.0));
    if ((quality >= 1u && (packed_policy_bits & 1u) != 0u)) {
        return float3(0.06, 0.20, 1.0);
    }
    if ((quality >= 2u && policy.r >= 0.5)) {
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


float3 apply_volumetric_fog(float3 color, float2 uv, float depth) {
if ((settings.scene.y <= 0.5 || !valid_depth(depth))) {
        return color;
    }
    
    
    let volume = sample_integrated_fog(uv, min(depth, FROXEL_FAR));
    let transmittance = clamp(volume.a, 0.0, 1.0);
    return color * transmittance + max(volume.rgb, float3(0.0));
}


float3 apply_sky_volumetric_fog(float3 color, float2 uv) {
if ((settings.scene.y <= 0.5)) {
        return color;
    }
    let grid = clamp(uv, float2(0.0), float2(0.999999)) * float2(float(FROXEL_X - 1u), float(FROXEL_Y - 1u));
    let cell = uint2(floor(grid));
    let t = frac(grid);
    let base = FROXEL_Z * FROXEL_X * FROXEL_Y + cell.y * FROXEL_X + cell.x;
    let volume = lerp(
        lerp(integrated_fog[base], integrated_fog[base + 1u], t.x),
        lerp(integrated_fog[base + FROXEL_X], integrated_fog[base + FROXEL_X + 1u], t.x),
        t.y
    );
    return color * clamp(volume.a, 0.0, 1.0) + max(volume.rgb, float3(0.0));
}


float void_water_distance(float3 ray) {
let extent = settings.underwater.w;
    let eye = settings.camera_pos_time.xyz;
    if ((extent <= 0.0 || ray.y > -1.0e-4 || eye.y <= settings.underwater.z)) {
        return 0.0;
    }
    let distance_to_plane = (settings.underwater.z - eye.y) / ray.y;
    let hit = eye + ray * distance_to_plane;
    if ((max(abs(hit.x - settings.cloud_foreground.y), abs(hit.z - settings.cloud_foreground.z)) > extent)) {
        return 0.0;
    }
    return min(distance_to_plane, 999990.0);
}


float3 apply_void_atmosphere(float3 color, float2 uv) {
let hazy = settings.legacy_weather.w > 0.5;
    if ((settings.scene.y <= 0.5 && !hazy)) {
        return color;
    }
    let ray = world_ray(uv);
    let water = void_water_distance(ray);
    var result = color;
    if ((water > 0.0)) {
        result = apply_volumetric_fog(result, uv, water);
    } else {
        result = apply_sky_volumetric_fog(result, uv);
    }
    if ((hazy)) {
        result = apply_precipitation_haze(result, uv, water, ray.y);
    }
    return result;
}


float2 precipitation_haze_field(float2 uv) {
let mask_dims = textureDimensions(rain_haze_mask, 0);
    if ((mask_dims.x == 0u || mask_dims.y == 0u)) {
        return float2(1.0, 0.5);
    }
    let field = textureSampleLevel(
        rain_haze_mask,
        scene_sampler,
        clamp(uv, float2(0.0), float2(1.0)),
        0.0
    ).rg;
    return clamp(field, float2(0.0), float2(1.0));
}


float precipitation_travel(float depth, float ray_y, float start) {
if ((valid_depth(depth))) {
        return max(depth - start, 0.0);
    }
    let climb = max(ray_y, 1.0e-4) / PRECIPITATION_HAZE_HEIGHT;
    return exp(-climb * start) / climb;
}


float3 apply_precipitation_haze(float3 color, float2 uv, float depth, float ray_y) {
let rain_enabled = settings.rain.x > 0.5;
    let snow_clouds = clamp(settings.snow_haze.x, 0.0, 5.0);
    if ((!rain_enabled && snow_clouds <= 0.001)) {
        return color;
    }

    let haze_field = precipitation_haze_field(uv);
    let exposure = haze_field.x;
    if ((exposure <= 0.001)) {
        return color;
    }
    
    let air_light = settings.legacy_weather.x;
    var result = color;
    if ((rain_enabled)) {
        
        
        
        
        let intensity = clamp(settings.rain.y, 0.0, 1.0);
        
        
        let haze_strength = clamp(settings.rain.z, 0.0, 1.0);
        let gust = haze_field.y;
        
        
        
        let heavy = smoothstep(0.72, 1.0, intensity);
        let haze_start = lerp(768.0, 620.0, heavy);
        let distance = precipitation_travel(depth, ray_y, haze_start);
        let density = lerp(0.000110, 0.000335, intensity) * lerp(1.0, 1.34, heavy) * haze_strength;
        
        
        
        let curtain = lerp(0.78, 1.0, gust);
        let extinction = 1.0 - exp(-distance * density * curtain);
        let maximum = lerp(0.31, 0.74, intensity) * lerp(1.0, 1.10, heavy) * haze_strength;
        let amount = clamp(extinction, 0.0, maximum) * exposure;

        
        
        let sun_tint = max(settings.cloud_sun_color.rgb, float3(0.04));
        let sun_brightness = clamp(luminance(sun_tint), 0.0, 1.0);
        let rain_air = float3(0.39, 0.47, 0.57) * lerp(0.94, 1.0, sun_brightness);
        let scene_luma = luminance(color);
        let haze_color = rain_air * lerp(0.62, 1.08, clamp(scene_luma, 0.0, 1.0)) * air_light;
        result = lerp(result, haze_color, amount);
    }

    if ((snow_clouds > 0.001)) {
        
        
        
        let travel = precipitation_travel(depth, ray_y, 490.0);
        let density = 0.000145 * sqrt(snow_clouds);
        let curtain = lerp(0.90, 1.0, haze_field.y);
        let extinction = 1.0 - exp(-travel * density * curtain);
        let maximum = clamp(0.40 + 0.105 * (snow_clouds - 1.0), 0.0, 0.78);
        let amount = min(extinction, maximum) * exposure;
        
        
        let sun_brightness = clamp(luminance(max(settings.cloud_sun_color.rgb,
            float3(0.04))), 0.0, 1.0);
        let snow_air = float3(0.78, 0.84, 0.91) * lerp(0.77, 0.93, sun_brightness) * air_light;
        result = lerp(result, snow_air, amount);
    }
    return result;
}


float3 apply_legacy_weather_air(float3 color_in, float2 uv, float depth) {
var color = color_in;
    let space = clamp(settings.legacy_weather.y, 0.0, 1.25);
    let has_surface = valid_depth(depth);

    if ((space > 0.001 && has_surface)) {
        
        
        let travel = max(depth - 820.0, 0.0);
        let extinction = 1.0 - exp(-travel * 0.000075 * space);
        let amount = min(extinction, 0.12 * min(space, 1.0));
        let cold_dust = float3(0.18, 0.225, 0.29);
        color = lerp(color, cold_dust, amount);
    }

    return color;
}


bool post_feature(uint bit) {
return (POST_FEATURES & bit) != 0u;
}


int2 post_depth_pixel(float2 uv) {
let dims = textureDimensions(linear_depth_texture);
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
    if ((settings.film.z > 0.5)) {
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

    if ((post_feature(POST_FEATURE_REFLECTION_DEBUG) && settings.taa_params.y > 0.5)) {
        color = reflection_debug_color(pixel, centre_depth, color);
        return float4(color, 1.0);
    }

    if ((post_feature(POST_FEATURE_FXAA) && fxaa_enabled)) {
        color = fxaa_color(input.uv, texel);
    }

    if ((post_feature(POST_FEATURE_MOTION_BLUR))) {
        color = camera_motion_blur(input.uv, color, centre_depth);
    }
    if ((post_feature(POST_FEATURE_DOF))) {
        color = depth_of_field(input.uv, color, centre_depth);
    }

    
    
    if ((post_feature(POST_FEATURE_DEPTH_EFFECTS))) {
        if ((valid_depth(centre_depth))) {
            let world = world_position(input.uv, centre_depth);
            let normal = surface_normal(pixel);
            let puddle = post_puddle_amount(world, normal.y);
            color = finalize_puddle_film(color, world, puddle);
            color = temporal_ssr_color(pixel, centre_depth, color, puddle);
            let contact_factor = contact_shadow_factor(pixel, world, centre_depth);
            if ((settings.scene.x > 1.5)) {
                return float4(contact_shadow_debug_color(contact_factor), 1.0);
            }
            color *= contact_factor;
            if ((ssao_enabled)) {
                color *= ssao_factor(pixel, centre_depth);
            }
            color = apply_volumetric_fog(color, input.uv, centre_depth);
            if ((settings.legacy_weather.w > 0.5)) {
                color = apply_precipitation_haze(color, input.uv, centre_depth, 0.0);
            }
        } else {
            color = apply_void_atmosphere(color, input.uv);
        }
    }

    if ((post_feature(POST_FEATURE_WEATHER_AIR))) {
        color = apply_legacy_weather_air(color, input.uv, centre_depth);
    }

    if ((settings.color.y == 5.0) || (settings.color.z > 1.5)) {
        color += textureSampleLevel(bloom_half_texture, scene_sampler, input.uv, 0.0).rgb;
    } else if ((post_feature(POST_FEATURE_BLOOM) && bloom_enabled)) {
        let levels = bloom_levels(input.uv);
        
        color += bloom_color(levels) * (0.32 * (1.0 + 0.6 * settings.weather_look.y));
        if ((halation_enabled)) {
            let red_return = halation_red_levels(levels);
            color = apply_film_halation(color, red_return);
        }
    } else if ((post_feature(POST_FEATURE_HALATION) && halation_enabled)) {
        let red_return = halation_red(input.uv);
        color = apply_film_halation(color, red_return);
    }

    if ((post_feature(POST_FEATURE_NIGHT))) {
        color = native_night_scene(color, input.uv);
    }
    color = post_exposed_display(color);

    color = output_gamma_color(color, gamma);
    color = purple_fringe_color(input.uv, color);
    color = apply_rain_grade(color, settings.weather_look.y);
    color = apply_color_lut(color);
    color = post_vignette(color, input.uv);
    color = film_grain(color, input.uv);
    
    color = post_overbright_gain(color);
    if ((abs(settings.color.y - 3.0) > 0.25)) {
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
    return float4(djk_select(color, color * 2.0, settings.snow_haze.w > 0.5), 1.0);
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
    if ((valid_depth(centre_depth))) {
        let world = world_position(input.uv, centre_depth);
        let normal = surface_normal(pixel);
        let puddle = post_puddle_amount(world, normal.y);
        color = finalize_puddle_film(color, world, puddle);
        color = apply_volumetric_fog(color, input.uv, centre_depth);
        if ((settings.legacy_weather.w > 0.5)) {
            color = apply_precipitation_haze(color, input.uv, centre_depth, 0.0);
        }
    } else {
        color = apply_void_atmosphere(color, input.uv);
    }
    color = apply_legacy_weather_air(color, input.uv, centre_depth);

    color = native_night_scene(color, input.uv);
    color = post_exposed_display(color);
    color = output_gamma_color(color, gamma);
    color = apply_rain_grade(color, settings.weather_look.y);
    color = apply_color_lut(color);
    color = post_vignette(color, input.uv);
    color = post_overbright_gain(color);
    if ((abs(settings.color.y - 3.0) > 0.25)) {
        color = output_dither_srgb8(color, input.position.xy);
    }
    return float4(color, 1.0);
}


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

    if ((settings.taa_params.y > 0.5)) {
        let debug_color = reflection_debug_color(pixel, centre_depth, scene(input.uv));
        TaaFragmentOut debug_out = (TaaFragmentOut)0;
        debug_out.display = float4(debug_color, 1.0);
        debug_out.history = float4(debug_color, 1.0);
        return debug_out;
    }

    let taa = taa_resolve_bevy(input.uv);
    let temporal_history = taa.color;
    var color = taa_display_color(taa.color);

    if ((fxaa_enabled)) {
        color = fxaa_color(input.uv, texel);
    }

    color = camera_motion_blur(input.uv, color, centre_depth);
    color = depth_of_field(input.uv, color, centre_depth);

    if ((valid_depth(centre_depth))) {
        let world = world_position(input.uv, centre_depth);
        let normal = surface_normal(pixel);
        let puddle = post_puddle_amount(world, normal.y);
        color = finalize_puddle_film(color, world, puddle);
        color = temporal_ssr_color(pixel, centre_depth, color, puddle);
        let contact_factor = contact_shadow_factor(pixel, world, centre_depth);
        if ((settings.scene.x > 1.5)) {
            let debug_color = float4(contact_shadow_debug_color(contact_factor), 1.0);
            return djk_make_TaaFragmentOut(debug_color, debug_color);
        }
        color *= contact_factor;
        if ((ssao_enabled)) {
            color *= ssao_factor(pixel, centre_depth);
        }
        color = apply_volumetric_fog(color, input.uv, centre_depth);
        if ((settings.legacy_weather.w > 0.5)) {
            color = apply_precipitation_haze(color, input.uv, centre_depth, 0.0);
        }
    } else {
        color = apply_void_atmosphere(color, input.uv);
    }

    color = apply_legacy_weather_air(color, input.uv, centre_depth);

    if ((settings.color.y == 5.0) || (settings.color.z > 1.5)) {
        color += textureSampleLevel(bloom_half_texture, scene_sampler, input.uv, 0.0).rgb;
    } else if ((bloom_enabled)) {
        let levels = bloom_levels(input.uv);
        
        color += bloom_color(levels) * (0.32 * (1.0 + 0.6 * settings.weather_look.y));
        if ((halation_enabled)) {
            let red_return = halation_red_levels(levels);
            color = apply_film_halation(color, red_return);
        }
    } else if ((halation_enabled)) {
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
    TaaFragmentOut djk_out = (TaaFragmentOut)0;
    
    
    
    var display_color = color;
    if ((abs(settings.color.y - 3.0) > 0.25)) {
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
var current = textureLoad(scene_texture, taa_pixel_from_uv(input.uv, textureDimensions(scene_texture)), 0).rgb;
    if ((settings.taa_params.x > 0.5)) {
        current = taa_tonemap(current);
    }
    TaaFragmentOut djk_out = (TaaFragmentOut)0;
    let thermal = thermal_post_color(input.uv, input.position.xy);
    djk_out.display = float4(djk_select(thermal, thermal * 2.0, settings.snow_haze.w > 0.5), 1.0);
    djk_out.history = float4(current, 1.0);
    return djk_out;
}


[shader("fragment")]
TaaFragmentOut fs_main_taa_nir(VertexOut input) {
var current = textureLoad(scene_texture, taa_pixel_from_uv(input.uv, textureDimensions(scene_texture)), 0).rgb;
    if ((settings.taa_params.x > 0.5)) { current = taa_tonemap(current); }
    TaaFragmentOut djk_out = (TaaFragmentOut)0;
    djk_out.display = float4(nir_photo_color(input.uv), 1.0);
    djk_out.history = float4(current, 1.0);
    return djk_out;
}


float3 nir_photo_color(float2 uv) {
let dims = int2(textureDimensions(linear_depth_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    let depth = textureLoad(linear_depth_texture, pixel, 0).x;
    let rgb = max(scene(uv), float3(0.0));
    let visible = luminance(rgb);
    var reflected = 0.0;
    if ((!valid_depth(depth))) {
        
        
        reflected = 0.018 + 0.12 * smoothstep(0.4, 1.3, visible)
            + 0.85 * smoothstep(1.4, 5.0, visible);
    } else {
        let policy = textureLoad(reflection_policy_texture, pixel, 0);
        var reflectance = clamp(policy.b, 0.02, 0.80);
        
        if ((policy.r < 0.5 && policy.b > 0.822)) {
            
            
            
            let anatomy = clamp((policy.b - 0.83) / 0.17, 0.0, 1.0);
            reflectance = 0.64 + 0.19 * anatomy;
        } else if ((policy.r < 0.5 && policy.b > 0.804)) {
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
    
    return djk_select(djk_linear, djk_linear * 2.0, settings.snow_haze.w > 0.5);
}


uint thermal_class(float4 policy) {
if ((policy.r < 0.5 && policy.b > 0.822)) { return THERMAL_CLASS_BODY; }
    if ((policy.r < 0.5 && policy.b > 0.804)) { return THERMAL_CLASS_PROP; }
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
let dims = int2(textureDimensions(linear_depth_texture));
    let p = clamp(pixel, int2(0), dims - int2(1));
    ThermalTap djk_out = (ThermalTap)0;
    djk_out.depth = textureLoad(linear_depth_texture, p, 0).x;
    let uv = (float2(p) + float2(0.5)) / float2(dims);
    djk_out.lum = luminance(max(textureSampleLevel(scene_texture, scene_sampler, uv, 0.0).rgb, float3(0.0)));
    let emitter = thermal_emitter(djk_out.lum);
    if ((!valid_depth(djk_out.depth))) {
        
        
        djk_out.heat = lerp(THERMAL_SKY_HEAT, 1.0, emitter);
        djk_out.warm = emitter;
        djk_out.class_id = THERMAL_CLASS_WORLD;
        return djk_out;
    }
    let policy = textureLoad(reflection_policy_texture, p, 0);
    djk_out.class_id = thermal_class(policy);
    var heat = clamp(policy.b, 0.0, 0.8);
    var fade = thermal_air_fade(djk_out.depth);
    var warm = 0.0;
    if ((djk_out.class_id == THERMAL_CLASS_BODY)) {
        heat = thermal_body_heat(policy.b);
        
        fade *= 0.5;
        
        warm = (1.0 - fade) * clamp((heat - 0.25) / 0.625, 0.0, 1.0);
    } else if ((djk_out.class_id == THERMAL_CLASS_PROP)) {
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
        
        if ((valid_depth(depth) && depth < extent.y - 4.0)) {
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
if ((settings.color.z < 0.5)) {
        return float2(0.0);
    }
    let djk_half = luminance(textureSampleLevel(bloom_half_texture, scene_sampler, uv, 0.0).rgb);
    let wide = luminance(textureSampleLevel(bloom_quarter_texture, scene_sampler, uv, 0.0).rgb * 0.6
        + textureSampleLevel(bloom_eighth_texture, scene_sampler, uv, 0.0).rgb * 0.4);
    
    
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
        let angle = float(i) * 1.0471976 + djk_select(0.0, 0.5235988, outer);
        let radius = djk_select(5.0, 12.0, outer) * scale;
        let offset = int2(round(float2(cos(angle), sin(angle)) * radius));
        let tap = thermal_tap(pixel + offset);
        let w = djk_select(1.0, 0.6, outer);
        ring_weight += w;
        warm_weight += tap.warm * w;
        warm_heat += tap.warm * tap.heat * w;
        if ((tap.class_id == THERMAL_CLASS_WORLD && valid_depth(tap.depth)
            && abs(tap.depth - centre.depth) < centre.depth * 0.06 + 4.0)) {
            light_sum += tap.lum;
            light_weight += 1.0;
        }
    }

    
    
    if ((valid_depth(centre.depth) && centre.class_id == THERMAL_CLASS_WORLD)) {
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

    
    
    if ((warm_weight > 0.0 && centre.class_id != THERMAL_CLASS_BODY)) {
        let halo_heat = warm_heat / warm_weight * 0.85;
        let coverage = warm_weight / ring_weight;
        heat = max(heat, lerp(heat, halo_heat, pow(coverage, 0.75) * 0.85));
    }

    
    let glow = thermal_glow_heat(uv);
    heat = max(heat, lerp(heat, 0.78, glow.y * 0.8));
    heat = max(heat, lerp(heat, 1.0, glow.x));
    heat = max(heat, lerp(heat, 1.0, thermal_saber_heat(uv, centre.depth)));

    
    
    
    if ((settings.exposure_controls.w > 1.5)) {
        heat = 0.96 + 0.04 * heat;
    } else if ((settings.exposure_controls.w > 0.5)) {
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
    if ((mode == 2u)) { return float3(pow(t, 0.85)); } 
    if ((mode == 3u)) { return float3(1.0 - pow(t, 0.85)); } 
    if ((mode == 4u)) { 
        float3 djk_ramp[9] = {
            float3(0.00, 0.00, 0.04), float3(0.10, 0.02, 0.28),
            float3(0.33, 0.02, 0.50), float3(0.60, 0.04, 0.50),
            float3(0.84, 0.18, 0.30), float3(0.96, 0.42, 0.08),
            float3(1.00, 0.66, 0.06), float3(1.00, 0.86, 0.36),
            float3(1.00, 1.00, 0.92)};
return thermal_ramp9(t, djk_ramp);
    }
    
    
    float3 djk_ramp[9] = {
        float3(0.02, 0.00, 0.10), float3(0.05, 0.03, 0.38),
        float3(0.05, 0.20, 0.80), float3(0.00, 0.55, 0.90),
        float3(0.05, 0.80, 0.45), float3(0.70, 0.92, 0.10),
        float3(1.00, 0.75, 0.00), float3(1.00, 0.25, 0.02),
        float3(1.00, 0.95, 0.85)};
return thermal_ramp9(t, djk_ramp);
}


float3 thermal_srgb_decode(float3 c) {
let v = clamp(c, float3(0.0), float3(1.0));
    return djk_select(pow((v + float3(0.055)) / 1.055, float3(2.4)), v / 12.92, v <= float3(0.04045));
}


float3 thermal_post_color(float2 uv, float2 position) {
let mode = uint(round(settings.exposure_controls.z));
    let viewport = max(settings.aa.yz, float2(1.0));
    let scale = max(viewport.y / 1080.0, 0.5);
    let dims = int2(textureDimensions(linear_depth_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    var heat = thermal_heat(uv, pixel);
    let gamma = max(settings.color.x, 0.05);
    if ((mode == 5u)) {
        return pow(thermal_srgb_decode(float3(heat)), float3(1.0 / gamma));
    }

    
    
    let cell = uint2(position / max(round(scale), 1.0));
    let sensor_frame = uint(floor(max(settings.camera_pos_time.w, 0.0) * 30.0));
    heat += (grain_hash(cell, sensor_frame, 0x5bd1e995u) - 0.5) * 0.022;
    heat += (grain_hash(uint2(cell.x, 0u), 0u, 0x27d4eb2fu) - 0.5) * 0.010;
    var rgb = thermal_palette(heat, mode);

    if ((mode == 1u || mode == 4u)) {
        
        let row = uint(position.y) / uint(max(round(scale), 1.0));
        rgb *= djk_select(1.0, 0.9, (row & 1u) == 1u);
        let band = frac(uv.y - settings.camera_pos_time.w * 0.11) - 0.5;
        rgb *= 1.0 + 0.07 * exp(-band * band * 180.0);
    }
    let from_centre = (uv - float2(0.5)) * float2(viewport.x / viewport.y, 1.0);
    rgb *= 1.0 - 0.5 * smoothstep(0.55, 1.05, length(from_centre));
    return pow(thermal_srgb_decode(rgb), float3(1.0 / gamma));
}


float weather_hash12(float2 p) {
let p3 = frac(float3(p.x, p.y, p.x) * 0.1031);
    let q = p3 + float3(dot(p3, p3.yzx + float3(33.33)));
    return frac((q.x + q.y) * q.z);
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


WeatherField weather_default_field() {
WeatherField field = (WeatherField)0;
    field.exposure = 1.0;
    field.flat_area = 0.0;
    field.basin = 0.0;
    return field;
}


float weather_exposure_from_cover(float cover_y, float surface_y) {
if ((cover_y <= WEATHER_NO_COVER)) {
        return 1.0;
    }
    return 1.0 - smoothstep(6.0, 24.0, cover_y - surface_y);
}


float4 weather_field_load(Texture2D<float4> field, int2 texel) {
let dims = textureDimensions(field);
    let last = int2(int(dims.x) - 1, int(dims.y) - 1);
    return textureLoad(field, clamp(texel, int2(0), last), 0);
}


float weather_slope_slack(float normal_y, float texel_units) {
let ny = clamp(normal_y, 0.0, 1.0);
    if ((ny < 0.25)) {
        return 0.0;
    }
    let tangent = sqrt(max(1.0 - ny * ny, 0.0)) / ny;
    return min(tangent * texel_units * 1.5, 40.0);
}


#include "djk_shared/weather_cover.slang"


WeatherPuddle weather_puddle_shape(WeatherField field, float2 world_xz, float accumulation, float scatter_amount) {
WeatherPuddle puddle = (WeatherPuddle)0;
    puddle.coverage = 0.0;
    puddle.depth = 0.0;
    puddle.damp = 0.0;

    var level = 0.0;
    if ((field.basin > 0.001)) {
        level = field.basin * (0.14 + 1.6 * accumulation);
    }
    if ((field.flat_area > 0.02 && scatter_amount > 0.01)) {
        let eligibility = smoothstep(0.05, 0.6, field.flat_area);
        let amount = sqrt(smoothstep(0.0, 1.0, scatter_amount));
        let cluster = weather_puddle_cluster(world_xz);
        let scatter_level = amount * (0.235 + 0.15 * accumulation + (cluster - 0.5) * 0.14);
        level = max(level, scatter_level * eligibility);
    }
    if ((level <= 0.001)) {
        return puddle;
    }

    let submerged = level - weather_relief(world_xz);
    
    
    
    
    
    
    
    
    
    
    
    puddle.coverage = smoothstep(0.0, 0.055, submerged);
    puddle.depth = clamp(submerged / 0.10, 0.0, 1.0);
    
    
    puddle.damp = smoothstep(-0.18, 0.0, submerged);
    return puddle;
}
