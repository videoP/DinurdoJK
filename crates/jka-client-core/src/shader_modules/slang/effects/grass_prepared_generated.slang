// Ported from WGSL; edit this file.
// Loaded by renderer/screen_slang.rs.
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint4 textureLoad(Texture2D<uint4> tex, int2 p, int mip) { return tex.Load(int3(p, mip)); }
uint2 textureDimensions(Texture2D<uint4> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
float2 djk_unpack2x16float(uint v) { return unpackHalf2x16ToFloat(v); }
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
#include "djk_shared/interface__VertexInput_3af7cc88c298.slang"

struct VertexOutput {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world_position : TEXCOORD1;
    [[vk::location(2)]] float3 normal : TEXCOORD2;
    [[vk::location(3)]] float camera_distance_m : TEXCOORD3;
    [[vk::location(4)]] float blade_random : TEXCOORD4;
    [[vk::location(5)]] float4 baked_light : TEXCOORD5;
    [[vk::location(6)]] float4 ground_tint : TEXCOORD6;
    [[vk::location(7)]] nointerpolation uint fog_slot : TEXCOORD7;
    [[vk::location(10)]] nointerpolation float2 burn : TEXCOORD10;
};

struct LoadedPrepared {
    float3 root_world;
    float authored_height_scale;
    uint fog_slot;
    float camera_distance_m;
    float crushed_factor;
    float height_offset;
    float width_scale;
    float sin_turn;
    float cos_turn;
    float bend_base_coeff;
    float turbulence_base;
    float turbulence_tip;
    float blade_random;
    float4 baked_light;
    float4 ground_tint;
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

[[vk::binding(2, 1)]] SamplerState noise_sampler : register(s2, space1);

[[vk::binding(3, 1)]] ConstantBuffer<GrassGlobals> grass : register(b3, space1);

[[vk::binding(4, 1)]] Texture2D<float4> blade_detail : register(t4, space1);
#include "djk_shared/helpers__declarations_dec9f93d1729.slang"

[[vk::binding(0, 3)]] StructuredBuffer<uint> prepared_instances : register(t0, space3);

uint djk_length_prepared_instances() { uint n, stride; prepared_instances.GetDimensions(n,stride); return n; }

static const float PI = 3.14159265358979323846;

static const uint PREPARED_WORDS = 11u;

float3 rotate_y(float3 v, float angle);

float2 tuft_sprite_uv(float2 uv, uint2 size);

float3 tuft_offset(float3 card, float height, float width_ratio, float random, float yaw_random, float camera_distance_m, float2 impulse_bend, float2 wind);

float grass_burn_delta(uint now, uint start_tick);

float2 grass_burn_sample(int2 cell, uint now);

float2 grass_burn_state(float3 root);

float3 grass_char_albedo(float3 albedo, float2 burn);

float3 grass_burn_emission(float2 burn, float height, float random);

float ease_in_quartic(float x);
#include "djk_shared/shadows__sample_shadow_map_bevy_hardware_9e42243b3d59.slang"

float shader_sun_sky_admission(float3 world_position, int cascade);

float cascaded_shadow_visibility(float3 world_position, float3 normal);

LoadedPrepared load_prepared(uint index);

float grass_legacy_srgb_channel_to_linear(float value);

float3 grass_legacy_authored_fog_color(float3 color);

float3 apply_grass_legacy_fog(float3 rgb, float3 world_position, uint fog_slot);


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
#include "djk_shared/shadows__sample_shadow_map_bevy_hardware_7da4486b5ef6.slang"


LoadedPrepared load_prepared(uint index) {
let base = index * PREPARED_WORDS;
    let camera_crush = djk_unpack2x16float(prepared_instances[base + 4u]);
    let hw = djk_unpack2x16float(prepared_instances[base + 5u]);
    let turn = djk_unpack2x16float(prepared_instances[base + 6u]);
    let bend0 = djk_unpack2x16float(prepared_instances[base + 7u]);
    let bend1 = djk_unpack2x16float(prepared_instances[base + 8u]);
    LoadedPrepared result = (LoadedPrepared)0;
    result.root_world = asfloat(uint3(
        prepared_instances[base + 0u],
        prepared_instances[base + 1u],
        prepared_instances[base + 2u]));
    let height_fog_word = prepared_instances[base + 3u];
    result.authored_height_scale = asfloat(height_fog_word & 0xffffff00u);
    result.fog_slot = height_fog_word & 0xffu;
    result.camera_distance_m = camera_crush.x;
    result.crushed_factor = camera_crush.y;
    result.height_offset = hw.x;
    result.width_scale = hw.y;
    result.sin_turn = turn.x;
    result.cos_turn = turn.y;
    result.bend_base_coeff = bend0.x;
    result.turbulence_base = bend0.y;
    result.turbulence_tip = bend1.x;
    result.blade_random = bend1.y;
    result.baked_light = unpack4x8unorm(prepared_instances[base + 9u]);
    result.ground_tint = unpack4x8unorm(prepared_instances[base + 10u]);
    return result;
}


[shader("vertex")]
VertexOutput vs_main(VertexInput input) {
let instance = load_prepared(input.instance_index);
    let world_scale = grass.params.x;
    let height_factor = 1.0 - input.uv.y;

    if ((grass.interaction_info.x > 0.5)) {
        let tuft_vertex = tuft_offset(input.position, instance.authored_height_scale * grass.params.w * world_scale,
            tuft_params.y, instance.blade_random, instance.turbulence_tip, instance.camera_distance_m,
            float2(instance.sin_turn, instance.cos_turn), float2(instance.bend_base_coeff, instance.turbulence_base));

        let world_position = instance.root_world + tuft_vertex / world_scale;
        VertexOutput djk_out = (VertexOutput)0;
        djk_out.position = mul(float4(world_position, 1.0), camera.view_proj);
        djk_out.uv = input.uv;
        djk_out.world_position = world_position;
        djk_out.normal = float3(0.0, 1.0, 0.0);
        djk_out.camera_distance_m = instance.camera_distance_m;
        djk_out.blade_random = instance.blade_random;
        djk_out.baked_light = instance.baked_light;
        djk_out.ground_tint = instance.ground_tint;
        djk_out.fog_slot = instance.fog_slot;
        djk_out.burn = grass_burn_state(instance.root_world);
        return djk_out;
    }
    var vertex_m = input.position * instance.authored_height_scale;
    vertex_m.x *= instance.width_scale;
    vertex_m.y *= instance.height_offset * 1.20;
    let vertex_model = vertex_m;

    
    
    
    let h2 = height_factor * height_factor;
    let turbulence = lerp(instance.turbulence_base, instance.turbulence_tip, h2);
    let uncrushed_bend = instance.bend_base_coeff * height_factor + turbulence;
    
    
    
    let bend_angle = lerp(0.63 * PI, uncrushed_bend, instance.crushed_factor);
    let sin_bend = sin(bend_angle);
    let cos_bend = cos(bend_angle);

    let bent_vertex = float3(
        vertex_m.x,
        cos_bend * vertex_m.y - sin_bend * vertex_m.z,
        sin_bend * vertex_m.y + cos_bend * vertex_m.z);
    vertex_m = float3(
        instance.cos_turn * bent_vertex.x + instance.sin_turn * bent_vertex.z,
        bent_vertex.y,
        -instance.sin_turn * bent_vertex.x + instance.cos_turn * bent_vertex.z);
    let bent_normal = float3(0.0, -sin_bend, cos_bend);
    var blade_normal = float3(
        instance.sin_turn * bent_normal.z,
        bent_normal.y,
        instance.cos_turn * bent_normal.z);

    let root_m3 = instance.root_world * world_scale;
    let camera_m = camera.camera_pos_time.xyz * world_scale;
    let camera_offset_m = root_m3 - camera_m;
    let normal_world = normalize(blade_normal);
    let dot_nv = dot(normal_world, normalize(camera_offset_m));
    let sign_vertex = instance.cos_turn * vertex_model.x + instance.sin_turn * vertex_model.z;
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

    

    let world_position = instance.root_world + vertex_m / world_scale;
    VertexOutput djk_out = (VertexOutput)0;
    djk_out.position = mul(float4(world_position, 1.0), camera.view_proj);
    djk_out.uv = input.uv;
    djk_out.world_position = world_position;
    djk_out.normal = blade_normal;
    djk_out.camera_distance_m = instance.camera_distance_m;
    djk_out.blade_random = instance.blade_random;
    djk_out.baked_light = instance.baked_light;
    djk_out.ground_tint = instance.ground_tint;
    djk_out.fog_slot = instance.fog_slot;
    djk_out.burn = grass_burn_state(instance.root_world);
    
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
    var micro_variation = 1.0;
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
        micro_variation = lerp(0.72, 1.0, detail.g);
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
    let wetness = clamp(input.baked_light.a, 0.0, 1.0);
    if ((wetness > 0.001)) {
        
        
        let luma = dot(albedo, float3(0.2126, 0.7152, 0.0722));
        let wet_color = max(lerp(float3(luma), albedo, 1.14), float3(0.0)) * 0.74;
        albedo = lerp(albedo, wet_color, wetness);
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

    
    
    
    let baked = clamp(input.baked_light.rgb, float3(0.0), float3(1.5));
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

    var lit = albedo * (ambient + direct) + djk_select(edge_transmission, float3(0.0), tuft);
    if ((wetness > 0.001)) {
        
        
        
        let half_sum = toward_sun + view;
        let half_vector = half_sum * rsqrt(max(dot(half_sum, half_sum), 1.0e-6));
        let gloss = pow(wetness, 1.20);
        
        
        let specular = pow(max(abs(dot(normal, half_vector)), 0.0), lerp(70.0, 170.0, gloss));
        let fresnel = pow(1.0 - abs(dot(normal, view)), 5.0);
        let wet_sheen = grass.sun_color.rgb
            * grass.sun_direction_strength.w
            * sun_attenuation
            * gloss
            * (specular * 0.52 * micro_variation + fresnel * 0.010);
        lit += wet_sheen;
    }
    return float4(apply_grass_legacy_fog(lit + grass_burn_emission(input.burn, height_factor, input.blade_random), input.world_position, input.fog_slot), 1.0);
}


[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
return float4(0.0, 1.0, 0.0, 1.0);
}
