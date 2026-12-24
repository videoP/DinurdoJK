// Ported from WGSL; edit this file.
// Loaded by renderer/screen_slang.rs.
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint4 textureLoad(Texture2D<uint4> tex, int2 p, int mip) { return tex.Load(int3(p, mip)); }
uint2 textureDimensions(Texture2D<uint4> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
float4 unpack4x8unorm(uint v) { return float4(uint4(v, v >> 8u, v >> 16u, v >> 24u) & 255u) / 255.0; }

struct CameraUniform {
    float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};
#include "djk_shared/simulation__GrassGlobals_bab9237b97aa.slang"
#include "djk_shared/shadows__ShadowSettings_eae0e0d85d92.slang"
#include "djk_shared/interface__VertexInput_0534c9d5803d.slang"

struct LoadedGrassInstance {
    float3 position;
    float height;
    float4 baked_light;
    float4 ground_tint;
    float3 clump_values;
    uint fog_slot;
};

#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG false
#endif
static const bool ENABLE_LEGACY_FOG = DJK_ENABLE_LEGACY_FOG;

#ifndef DJK_ENABLE_GRASS_BURN
#define DJK_ENABLE_GRASS_BURN false
#endif
static const bool ENABLE_GRASS_BURN = DJK_ENABLE_GRASS_BURN;

[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera : register(b0, space0);

[[vk::binding(1, 1)]] Texture2D<float4> wind_noise : register(t1, space1);

[[vk::binding(2, 1)]] SamplerState noise_sampler : register(s2, space1);

[[vk::binding(3, 1)]] ConstantBuffer<GrassGlobals> grass : register(b3, space1);

[[vk::binding(4, 1)]] Texture2D<float4> blade_detail : register(t4, space1);
#include "djk_shared/helpers__declarations_dec9f93d1729.slang"

[[vk::binding(0, 3)]] StructuredBuffer<uint> grass_instances : register(t0, space3);

uint djk_length_grass_instances() { uint n, stride; grass_instances.GetDimensions(n,stride); return n; }

static const float PI = 3.14159265358979323846;

static const float TAU = 6.28318530717958647692;

static const float4 grassImpulseControl = float4(1.0, 0.6, 32.0, 4.0);

static const float2 grassImpulseAfterWindParams = float2(1.5, 6.0);

float hash12(float2 x);

float3 rotate_y(float3 v, float angle);

float2 tuft_sprite_uv(float2 uv, uint2 size);

float3 tuft_offset(float3 card, float height, float width_ratio, float random, float yaw_random, float camera_distance_m, float2 impulse_bend, float2 wind);

float grass_burn_delta(uint now, uint start_tick);

float2 grass_burn_sample(int2 cell, uint now);

float2 grass_burn_state(float3 root);

float3 grass_char_albedo(float3 albedo, float2 burn);

float3 grass_burn_emission(float2 burn, float height, float random);

float ease_in_quartic(float x);
#include "djk_shared/simulation__grassAfterImpulseWind_723b2bfac0cf.slang"

float3 grass_contact(float3 root, float random);

float2 tuft_wind(float3 root, float random, float time, float world_angle, float weather_speed);
#include "djk_shared/shadows__sample_shadow_map_bevy_hardware_9e42243b3d59.slang"

float shader_sun_sky_admission(float3 world_position, int cascade);

float cascaded_shadow_visibility(float3 world_position, float3 normal);

LoadedGrassInstance load_grass_instance(uint index);

float grass_legacy_srgb_channel_to_linear(float value);

float3 grass_legacy_authored_fog_color(float3 color);

float3 apply_grass_legacy_fog(float3 rgb, float3 world_position, uint fog_slot);
#include "djk_shared/helpers__hash12_219aacdfc2ec.slang"


float3 rotate_y(float3 v, float angle) {
let s = sin(angle);
    let c = cos(angle);
    return float3(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
}
#include "djk_shared/materials__tuft_sprite_uv_903a566b9942.slang"
#include "djk_shared/simulation__grass_burn_delta_a952bd554031.slang"


float ease_in_quartic(float x) {
let a = x * x;
    return a * a;
}
#include "djk_shared/simulation__grassAfterImpulseWind_4169f66247e4.slang"
#include "djk_shared/shadows__sample_shadow_map_bevy_hardware_7da4486b5ef6.slang"


LoadedGrassInstance load_grass_instance(uint index) {
let base = index * 6u;
    LoadedGrassInstance result = (LoadedGrassInstance)0;
    result.position = asfloat(uint3(
        grass_instances[base + 0u],
        grass_instances[base + 1u],
        grass_instances[base + 2u]));
    let height_fog_word = grass_instances[base + 3u];
    result.height = asfloat(height_fog_word & 0xffffff00u);
    result.fog_slot = height_fog_word & 0xffu;
    let baked_word = grass_instances[base + 4u];
    let ground_word = grass_instances[base + 5u];
    result.baked_light = unpack4x8unorm(baked_word);
    result.ground_tint = unpack4x8unorm(ground_word);
    let packed_clump = ((baked_word >> 24u) & 0xffu) | (((ground_word >> 24u) & 0xffu) << 8u);
    result.clump_values = float3(
        float(packed_clump & 31u) / 31.0,
        float((packed_clump >> 5u) & 31u) / 31.0,
        float((packed_clump >> 10u) & 31u) / 31.0);
    result.ground_tint.a = float((packed_clump >> 15u) & 1u);
    return result;
}


[shader("vertex")]
VertexOutput vs_main(VertexInput input) {
let instance = load_grass_instance(input.blade_index);
    let world_scale = grass.params.x;
    let clumping_factor = grass.params.y;
    let time = camera.camera_pos_time.w;
    let gust_wave = sin(time * 0.83) * 0.65 + sin(time * 1.71 + 1.9) * 0.35;
    let shift_wave = sin(time * 0.13) * 0.7 + sin(time * 0.047 + 2.4) * 0.3;
    let base_world_angle = grass.params.z;
    let base_wind_dir = float2(cos(base_world_angle), sin(base_world_angle));
    let prevailing_world_angle = base_world_angle + grass.weather_wind.z * shift_wave;
    let gust_scale = max(0.0, 1.0 + grass.weather_wind.y * gust_wave);
    let wind_speed = max(grass.weather_wind.w, 0.0) * gust_scale;
    
    
    
    let wind_advection_offset = base_wind_dir * max(grass.weather_wind.x, 0.0) * time;
    let reference_sprite_height = max(grass.params.w, 0.0001);

    let root_world = instance.position;
    let root_m3 = root_world * world_scale;
    let camera_m = camera.camera_pos_time.xyz * world_scale;
    let height_factor = 1.0 - input.uv.y;

    let hash0 = hash12(root_m3.xz);
    let hash1 = hash12(-root_m3.zx);
    
    
    
    let clump0 = instance.clump_values.x;
    let clump1 = instance.clump_values.y;
    let clump2 = instance.clump_values.z;

    
    let camera_offset_m = root_m3 - camera_m;
    let camera_distance_m = length(camera_offset_m);
    let height_offset = lerp(0.4, 2.0, lerp(hash0, clump0, 0.8));

    let authored_height_scale = max(instance.height / reference_sprite_height, 0.05);
    var vertex_m = input.position * authored_height_scale;
    
    vertex_m.x *= 0.80;
    vertex_m.x *= lerp(0.6, 1.0, hash1);
    vertex_m.x *= 1.0 + min(ease_in_quartic(0.033 * camera_distance_m), 75.0);
    vertex_m.y *= height_offset * 1.20;
    let vertex_model = vertex_m;

    
    
    
    
    
    
    let contact = grass_contact(root_world, hash1);
    if ((grass.interaction_info.x > 0.5)) {
        
        let tuft_vertex = tuft_offset(input.position, grass.params.w * world_scale,
            tuft_params.y, hash1, hash0, camera_distance_m, contact.xy,
            tuft_wind(root_world, hash1, time, prevailing_world_angle, wind_speed));

        let world_position = root_world + tuft_vertex / world_scale;
        VertexOutput djk_out = (VertexOutput)0;
        djk_out.position = mul(float4(world_position, 1.0), camera.view_proj);
        djk_out.uv = input.uv;
        djk_out.world_position = world_position;
        djk_out.normal = float3(0.0, 1.0, 0.0);
        
        
        djk_out.camera_distance_m = camera_distance_m;
        djk_out.blade_random = hash1;
        djk_out.baked_light = instance.baked_light.rgb;
        djk_out.ground_tint = instance.ground_tint;
        djk_out.fog_slot = instance.fog_slot;
        djk_out.burn = grass_burn_state(root_world);
        return djk_out;
    }
    let crushed_factor = contact.z;
    let turn_angle_base = (lerp(-0.15, 0.15, hash0) + clump2 * clumping_factor) * TAU;
    let advected_root = root_m3.xz - wind_advection_offset;
    let direction_noise = textureSampleLevel(
        wind_noise,
        noise_sampler,
        advected_root.yx * 0.005,
        0.0).x;
    let local_world_angle = prevailing_world_angle + (direction_noise * 2.0 - 1.0) * (PI / 6.0);
    
    
    let wind_direction = 0.5 * PI - local_world_angle;
    var wind_strength = lerp(
        0.25,
        1.0,
        textureSampleLevel(
            wind_noise,
            noise_sampler,
            advected_root * 0.025,
            0.0).x) * crushed_factor;
    wind_strength *= wind_strength;
    wind_strength = min(wind_strength * lerp(0.6, 0.7, hash1) * wind_speed, 1.0);
    var turn_angle = lerp(turn_angle_base, wind_direction, wind_strength);
    if ((crushed_factor < 0.999 && dot(contact.xy, contact.xy) > 0.0001)) {
        turn_angle = atan2(contact.x, contact.y);
    }

    let bend_angle_base = lerp(0.12, 0.25, hash1 + height_offset * 0.1) * PI * height_factor;
    let turbulence_time = time + height_factor * height_factor * 0.25;
    let turbulence_root = root_m3.xz
        - base_wind_dir * max(grass.weather_wind.x, 0.0) * turbulence_time;
    var wind_strength_turbulence = lerp(
        0.25,
        1.0,
        textureSampleLevel(
            wind_noise,
            noise_sampler,
            turbulence_root * 0.025,
            0.0).x);
    wind_strength_turbulence *= wind_strength_turbulence;
    wind_strength_turbulence *= lerp(0.16, 0.25 * hash0, clump1) * PI * min(wind_speed, 1.0);
    let bend_angle = lerp(0.63 * PI, bend_angle_base + wind_strength_turbulence, crushed_factor);

    
    
    
    let sin_bend = sin(bend_angle);
    let cos_bend = cos(bend_angle);
    let sin_turn = sin(turn_angle);
    let cos_turn = cos(turn_angle);
    let bent_vertex = float3(
        vertex_m.x,
        cos_bend * vertex_m.y - sin_bend * vertex_m.z,
        sin_bend * vertex_m.y + cos_bend * vertex_m.z);
    vertex_m = float3(
        cos_turn * bent_vertex.x + sin_turn * bent_vertex.z,
        bent_vertex.y,
        -sin_turn * bent_vertex.x + cos_turn * bent_vertex.z);
    let bent_normal = float3(0.0, -sin_bend, cos_bend);
    var blade_normal = float3(
        sin_turn * bent_normal.z,
        bent_normal.y,
        cos_turn * bent_normal.z);

    
    let normal_world = normalize(blade_normal);
    let dot_nv = dot(normal_world, normalize(camera_offset_m));
    let sign_vertex = cos_turn * vertex_model.x + sin_turn * vertex_model.z;
    let thicken_direction = sign(round(sign_vertex * 1.0e6));
    let thicken_factor = ease_in_quartic(1.0 - abs(dot_nv)) * abs(vertex_model.x);

    let forward = normalize(camera.camera_forward.xyz);
    var camera_right = cross(forward, float3(0.0, 1.0, 0.0));
    if ((dot(camera_right, camera_right) < 0.000001)) {
        camera_right = float3(1.0, 0.0, 0.0);
    } else {
        camera_right = normalize(camera_right);
    }
    vertex_m += camera_right * thicken_factor * thicken_direction;

    

    let world_position = root_world + vertex_m / world_scale;
    VertexOutput djk_out = (VertexOutput)0;
    djk_out.position = mul(float4(world_position, 1.0), camera.view_proj);
    djk_out.uv = input.uv;
    djk_out.world_position = world_position;
    djk_out.normal = blade_normal;
    
    
    djk_out.camera_distance_m = camera_distance_m;
    djk_out.blade_random = hash1;
    djk_out.baked_light = instance.baked_light.rgb;
    djk_out.ground_tint = instance.ground_tint;
    djk_out.fog_slot = instance.fog_slot;
    djk_out.burn = grass_burn_state(root_world);
    
    return djk_out;
}
#include "djk_shared/simulation__grass_legacy_srgb_channel_to_linear_8b90b94d4fce.slang"


[shader("fragment")]
float4 fs_main(VertexOutput input) : SV_Target0 {
let fog_factor = exp(-input.camera_distance_m * 0.017);

    let tuft = grass.interaction_info.x > 0.5;
    
    
    var normal = normalize(rotate_y(input.normal, lerp(-0.12, 0.12, input.uv.x) * PI));
    normal = djk_select(lerp(float3(0.0, 1.0, 0.0), normal, fog_factor), float3(0.0, 1.0, 0.0), tuft);

    let height_factor = 1.0 - input.uv.y;
    float3 albedo = (float3)0;
    if ((tuft)) {
        let sprite = textureSample(blade_detail, noise_sampler, tuft_sprite_uv(input.uv, textureDimensions(blade_detail)));
        if ((djk_select((sprite.a <= tuft_params.x), (sprite.a >= -tuft_params.x), (tuft_params.x < 0.0)))) { discard; }
        albedo = sprite.rgb * (1.0 - pow(input.uv.y, 5.0));
    } else {
        albedo = lerp(grass.base_color.rgb, grass.tip_color.rgb, ease_in_quartic(height_factor));
        albedo *= lerp(0.1, 1.0, height_factor * height_factor);
        albedo = lerp(
            lerp(grass.base_color.rgb, grass.tip_color.rgb, 0.5) * 0.5,
            albedo,
            fog_factor);

        
        
        
        let detail_x = djk_select(input.uv.x, 1.0 - input.uv.x, input.blade_random > 0.5);
        let detail = textureSampleLevel(
            blade_detail,
            noise_sampler,
            float2(detail_x, input.uv.y),
            0.0).rgb;
        let blade_value = lerp(0.78, 1.20, input.blade_random);
        let detail_tint = float3(
            lerp(0.52, 1.43, detail.r),
            lerp(0.58, 1.38, detail.g),
            lerp(0.48, 1.28, detail.b));
        albedo *= detail_tint * blade_value;

        
        
        let dry_tip = smoothstep(0.72, 1.0, height_factor)
            * smoothstep(0.66, 0.91, input.blade_random * 0.55 + detail.b * 0.45);
        albedo = lerp(albedo, albedo * float3(1.06, 1.01, 0.82), dry_tip * 0.07);

        
        
        
        
        
        
        if ((input.ground_tint.a > 0.5)) {
            
            let near_reference = grass.base_color.rgb * 0.4
                + (grass.tip_color.rgb - grass.base_color.rgb) * (0.1 / 5.0 + 0.9 / 7.0);
            let far_reference = lerp(grass.base_color.rgb, grass.tip_color.rgb, 0.5) * 0.5;
            let reference_albedo = lerp(far_reference, near_reference, fog_factor);
            albedo *= input.ground_tint.rgb / max(reference_albedo, float3(0.001));
        }
    }
    albedo = grass_char_albedo(albedo, input.burn);
    let edge_distance = min(input.uv.x, 1.0 - input.uv.x);
    let edge_mask = 1.0 - smoothstep(0.008, 0.085, edge_distance);

    
    let toward_sun = normalize(grass.sun_direction_strength.xyz);
    let view = normalize(camera.camera_pos_time.xyz - input.world_position);
    
    let diffuse_factor = djk_select(pow(4.0, dot(normal, toward_sun)) / 4.0, max(dot(normal, toward_sun), 0.0), tuft);
    let sss_factor = djk_select(max(-dot(view, toward_sun), 0.0) * 0.5, 0.0, tuft);

    
    
    var shadow_visibility = 1.0;
    if ((grass.sun_direction_strength.w > 0.0)) {
        shadow_visibility = cascaded_shadow_visibility(input.world_position, normal);
    }
    let shadow_amount = clamp(shadow_settings.params.z, 0.0, 1.0);
    let sun_attenuation = lerp(1.0, shadow_visibility, shadow_amount);
    
    
    let direct = float3(diffuse_factor + sss_factor * 0.10)
        * grass.sun_color.rgb
        * grass.sun_direction_strength.w
        * sun_attenuation;

    
    
    
    
    let grazing = pow(1.0 - abs(dot(normal, view)), 1.45);
    let sun_through_blade = pow(1.0 - abs(dot(normal, toward_sun)), 1.25);
    let backlit = pow(max(-dot(view, toward_sun), 0.0), 0.70);
    let edge_sss = edge_mask
        * grazing
        * sun_through_blade
        * lerp(0.38, 1.0, backlit)
        * shadow_visibility;
    let edge_transmission = float3(1.0, 0.88, 0.20)
        * grass.sun_color.rgb
        * grass.sun_direction_strength.w
        * edge_sss
        * 0.135;

    
    
    
    let baked = clamp(input.baked_light, float3(0.0), float3(1.5));
    let baked_luma = dot(baked, float3(0.2126, 0.7152, 0.0722));
    let baked_tint = djk_select(float3(1.0), baked / max(baked_luma, 0.06), baked_luma > 0.01);
    let ambient_strength = lerp(0.08, 0.52, clamp(baked_luma, 0.0, 1.0));
    var ambient = baked_tint * ambient_strength;
    if (grass.relight.x > 0.5) {
        
        ambient = baked * 0.52;
    }
    if (grass.relight.x > 2.5) {
        ambient = grass.relight.yzw;
    }

    let lit = albedo * (ambient + direct) + djk_select(edge_transmission, float3(0.0), tuft);
    return float4(apply_grass_legacy_fog(lit + grass_burn_emission(input.burn, height_factor, input.blade_random), input.world_position, input.fog_slot), 1.0);
}


[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
return float4(0.0, 1.0, 0.0, 1.0);
}
