// Phase 3 grass source port; compile each entry independently.
#include "grass_compat.slang"
struct GrassUniform_tuft_params {
    float4 values;
};

struct CameraUniform {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};

#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG (false)
#endif
static const bool ENABLE_LEGACY_FOG = DJK_ENABLE_LEGACY_FOG;
#ifndef DJK_ENABLE_GRASS_BURN
#define DJK_ENABLE_GRASS_BURN (false)
#endif
static const bool ENABLE_GRASS_BURN = DJK_ENABLE_GRASS_BURN;

#include "grass_globals.slang"
struct ShadowSettings {
    column_major float4x4 view_proj[4];
    float4 split_depths;
    float4 light_direction_enabled;
    float4 params;
    float4 camera_forward;
    float4 cascade_texel_sizes;
    float4 bevy_params;
};
[[vk::binding(0, 0)]] ConstantBuffer<CameraUniform> camera : register(b0, space0);
[[vk::binding(2, 1)]] SamplerState noise_sampler : register(s2, space1);
[[vk::binding(3, 1)]] ConstantBuffer<GrassGlobals> grass : register(b3, space1);
#ifndef DJK_GRASS_TUFT
#define DJK_GRASS_TUFT -1
#endif
bool grass_uses_tufts() {
#if DJK_GRASS_TUFT == 1
    return true;
#elif DJK_GRASS_TUFT == 0
    return false;
#else
    return grass.interaction_info.x > 0.5;
#endif
}

[[vk::binding(4, 1)]] Texture2D<float4> blade_detail : register(t4, space1);
[[vk::binding(11, 1)]] ConstantBuffer<GrassUniform_tuft_params> tuft_params : register(b11, space1);
[[vk::binding(12, 1)]] Texture2D<uint4> grass_burn_field : register(t12, space1);
[[vk::binding(0, 2)]] Texture2DArray<float> shadow_texture : register(t0, space2);
[[vk::binding(1, 2)]] SamplerComparisonState shadow_sampler : register(s1, space2);
[[vk::binding(2, 2)]] ConstantBuffer<ShadowSettings> shadow_settings : register(b2, space2);
[[vk::binding(7, 2)]] Texture2DArray<float> sky_admission_texture : register(t7, space2);

[[vk::binding(0, 3)]] StructuredBuffer<uint> prepared_instances : register(t0, space3);

static const float PI = 3.14159265358979323846;
static const uint PREPARED_WORDS = 11u;

struct VertexInput {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    uint instance_index : SV_InstanceID;
};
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

float3 rotate_y(float3 v, float angle) {
    let s = sin(angle);
    let c = cos(angle);
    return float3(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
}

#include "grass_tuft_transform.slang"

#include "grass_burn.slang"

float ease_in_quartic(float x) {
    let a = x * x;
    return a * a;
}
float sample_shadow_map_bevy_hardware(float2 light_local, float depth, int cascade) {
    return wp_compare_level(shadow_texture, shadow_sampler, light_local, cascade, depth);
}

float sample_shadow_map_bevy_castano(float2 light_local, float depth, int cascade) {
    let shadow_map_size = float2(wp_dims(shadow_texture));
    let inv_shadow_map_size = 1.0 / shadow_map_size;
    let uv = light_local * shadow_map_size;
    var base_uv = floor(uv + 0.5);
    let ss = uv.x + 0.5 - base_uv.x;
    let tt = uv.y + 0.5 - base_uv.y;
    base_uv = (base_uv - 0.5) * inv_shadow_map_size;

    let uw0 = 4.0 - 3.0 * ss;
    let uw1 = 7.0;
    let uw2 = 1.0 + 3.0 * ss;
    let u0 = (3.0 - 2.0 * ss) / uw0 - 2.0;
    let u1 = (3.0 + ss) / uw1;
    let u2 = ss / uw2 + 2.0;

    let vw0 = 4.0 - 3.0 * tt;
    let vw1 = 7.0;
    let vw2 = 1.0 + 3.0 * tt;
    let v0 = (3.0 - 2.0 * tt) / vw0 - 2.0;
    let v1 = (3.0 + tt) / vw1;
    let v2 = tt / vw2 + 2.0;

    var sum = 0.0;
    sum += uw0 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw0 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v0) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw1 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v1) * inv_shadow_map_size, depth, cascade);
    sum += uw0 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u0, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw1 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u1, v2) * inv_shadow_map_size, depth, cascade);
    sum += uw2 * vw2 * sample_shadow_map_bevy_hardware(base_uv + float2(u2, v2) * inv_shadow_map_size, depth, cascade);
    return sum * (1.0 / 144.0);
}
float sample_cascade_shadow_legacy(float3 world_position, float3 normal, int cascade) {
    let clip = mul(shadow_settings.view_proj[uint(cascade)], float4(world_position, 1.0));
    if (clip.w <= 0.0) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    let uv = float2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || ndc.z <= 0.0 || ndc.z >= 1.0) {
        return 1.0;
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let receiver_normal = normalize(normal);
    let slope = 1.0 - max(dot(receiver_normal, -light_direction), 0.0);
    let bias = shadow_settings.params.y * (1.0 + slope * 4.0);
    let texel = 1.0 / max(shadow_settings.params.x, 1.0);
    var visibility = 0.0;
    for (var y: int = -1; y <= 1; y += 1) {
        for (var x: int = -1; x <= 1; x += 1) {
            let offset = float2(float(x), float(y)) * texel;
            visibility += wp_compare(shadow_texture, shadow_sampler, uv + offset, cascade, ndc.z - bias);
        }
    }
    return visibility / 9.0;
}
float sample_cascade_shadow_bevy(float3 world_position, float3 normal, int cascade) {
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let texel_size = shadow_settings.cascade_texel_sizes[uint(cascade)];
    let normal_offset = shadow_settings.bevy_params.y * texel_size * normal;
    let depth_offset = shadow_settings.bevy_params.x * -light_direction;
    let clip = mul(shadow_settings.view_proj[uint(cascade)], float4(world_position + normal_offset + depth_offset, 1.0));
    if (clip.w <= 0.0) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    if (any(ndc.xy < float2(-1.0)) || ndc.z < 0.0 || any(ndc > float3(1.0))) { return 1.0; }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    if (shadow_settings.params.w > 1.5) {
        return sample_shadow_map_bevy_castano(uv, ndc.z, cascade+5);
    }
    return min(sample_shadow_map_bevy_castano(uv, ndc.z, cascade), sample_shadow_map_bevy_castano(uv, ndc.z, cascade+5));
}

float shader_sun_sky_admission(float3 world_position, int cascade) {
    if (shadow_settings.params.w > 1.5) { return 1.0; }
    let mode = shadow_settings.camera_forward.w;
    if (mode < 0.5) {
        return 1.0;
    }
    let clip = mul(shadow_settings.view_proj[uint(cascade)], float4(world_position, 1.0));
    if (clip.w <= 0.0) {
        return 0.0;
    }
    let ndc = clip.xyz / clip.w;

    if (any(abs(ndc.xy) > float2(1.0))) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    let dims = int2(wp_dims(sky_admission_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    let sky_depth = wp_load(sky_admission_texture, pixel, cascade, 0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let clear_depth = djk_select(1.0, 0.0, bevy_mode);
    if (abs(sky_depth - clear_depth) < 0.000001) {
        return 0.0;
    }
    let receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
    let epsilon = 0.0005;
    return djk_select(
        djk_select(0.0, 1.0, sky_depth <= receiver_depth + epsilon),
        djk_select(0.0, 1.0, sky_depth >= receiver_depth - epsilon),
        bevy_mode
    );
}

float cascaded_shadow_visibility(float3 world_position, float3 normal) {
    if (camera.render_flags.x != 0u || shadow_settings.light_direction_enabled.w < 0.5) {
        return 1.0;
    }
    let camera_depth = max(dot(world_position - camera.camera_pos_time.xyz, normalize(shadow_settings.camera_forward.xyz)), 0.0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let cascade_count = int(shadow_settings.bevy_params.w + 0.5);
    var cascade = 0;
    if (camera_depth > shadow_settings.split_depths.x) { cascade = 1; }
    if (camera_depth > shadow_settings.split_depths.y) { cascade = 2; }
    if (camera_depth > shadow_settings.split_depths.z) { cascade = 3; }
    if (cascade >= cascade_count || camera_depth > shadow_settings.split_depths[uint(cascade)]) { return 1.0; }

    if (bevy_mode) {
        var visibility = sample_cascade_shadow_bevy(world_position, normal, cascade);
        let next_cascade = cascade + 1;
        if (next_cascade < cascade_count) {
            let this_far_bound = shadow_settings.split_depths[uint(cascade)];
            let next_near_bound = (1.0 - shadow_settings.bevy_params.z) * this_far_bound;
            if (camera_depth >= next_near_bound) {
                let next_visibility = sample_cascade_shadow_bevy(world_position, normal, next_cascade);
                visibility = lerp(visibility, next_visibility, (camera_depth - next_near_bound) / (this_far_bound - next_near_bound));
            }
        }
        return visibility * shader_sun_sky_admission(world_position, cascade);
    }

    var visibility = sample_cascade_shadow_legacy(world_position, normal, cascade);
    if (cascade < 2 && cascade + 1 < cascade_count) {
        let split = shadow_settings.split_depths[uint(cascade)];
        let blend_width = max(split * 0.08, 64.0);
        let blend = smoothstep(split - blend_width, split, camera_depth);
        if (blend > 0.0) {
            let next_visibility = sample_cascade_shadow_legacy(world_position, normal, cascade + 1);
            visibility = lerp(visibility, next_visibility, blend);
        }
    }
    return visibility * shader_sun_sky_admission(world_position, cascade);
}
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

LoadedPrepared load_prepared(uint index) {
    let base = index * PREPARED_WORDS;
    let camera_crush = wp_unpack_half(prepared_instances[base + 4u]);
    let hw = wp_unpack_half(prepared_instances[base + 5u]);
    let turn = wp_unpack_half(prepared_instances[base + 6u]);
    let bend0 = wp_unpack_half(prepared_instances[base + 7u]);
    let bend1 = wp_unpack_half(prepared_instances[base + 8u]);
    var result: LoadedPrepared = (LoadedPrepared)0;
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

    if (grass_uses_tufts()) {
        let tuft_vertex = tuft_offset(input.position, instance.authored_height_scale * grass.params.w * world_scale,
            tuft_params.values.y, instance.blade_random, instance.turbulence_tip, instance.camera_distance_m,
            float2(instance.sin_turn, instance.cos_turn), float2(instance.bend_base_coeff, instance.turbulence_base));

        let world_position = instance.root_world + tuft_vertex / world_scale;
        var djk_out: VertexOutput = (VertexOutput)0;
        djk_out.position = mul(camera.view_proj, float4(world_position, 1.0));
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
    if (dot(camera_right, camera_right) < 0.000001) {
        camera_right = float3(1.0, 0.0, 0.0);
    } else {
        camera_right = normalize(camera_right);
    }
    vertex_m += camera_right * thicken_factor * thicken_direction;


    let world_position = instance.root_world + vertex_m / world_scale;
    var djk_out: VertexOutput = (VertexOutput)0;
    djk_out.position = mul(camera.view_proj, float4(world_position, 1.0));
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

float grass_legacy_srgb_channel_to_linear(float value) {
    let c = clamp(value, 0.0, 1.0);
    return djk_select(c / 12.92, pow((c + 0.055) / 1.055, 2.4), c > 0.04045);
}

float3 grass_legacy_authored_fog_color(float3 color) {
    return float3(
        grass_legacy_srgb_channel_to_linear(color.r),
        grass_legacy_srgb_channel_to_linear(color.g),
        grass_legacy_srgb_channel_to_linear(color.b)
    );
}

float3 apply_grass_legacy_fog(float3 rgb, float3 world_position, uint fog_slot) {
    if (!ENABLE_LEGACY_FOG) {
        return rgb;
    }
    if (fog_slot != 0u) {
        let local_fog = grass.local_fog_color_depth[min(fog_slot, 255u)];
        if (local_fog.a > 0.0) {
            let radial = distance(world_position, camera.camera_pos_time.xyz)
                / max(local_fog.a, 0.001);
            let amount = clamp(radial * grass.legacy_fog_params.z, 0.0, 1.0);
            return lerp(rgb, grass_legacy_authored_fog_color(local_fog.rgb), amount);
        }
    }
    let mode = grass.legacy_fog_params.x;
    if (mode < 0.5) {
        return rgb;
    }
    let authored_depth = max(grass.legacy_fog_color_depth.a, 0.001);
    let scale = grass.legacy_fog_params.y;
    var amount = 0.0;
    if (mode < 1.5) {
        let forward_distance = max(
            dot(world_position - camera.camera_pos_time.xyz, normalize(camera.camera_forward.xyz)),
            0.0
        );
        let scaled = forward_distance / authored_depth * scale;
        amount = 1.0 - exp(-5.5412635 * scaled * scaled);
    } else {
        let radial = distance(world_position, camera.camera_pos_time.xyz) / authored_depth;
        amount = 1.0 - exp(-radial * scale * 0.26);
    }
    return lerp(rgb, grass.legacy_fog_color_depth.rgb, clamp(amount, 0.0, 1.0));
}
[shader("fragment")]
float4 fs_main(VertexOutput input) : SV_Target0 {
    let fog_factor = exp(-input.camera_distance_m * 0.017);

    var normal = normalize(rotate_y(input.normal, lerp(-0.12, 0.12, input.uv.x) * PI));
    normal = lerp(float3(0.0, 1.0, 0.0), normal, fog_factor);

    let height_factor = 1.0 - input.uv.y;
    var albedo: float3 = (float3)0;
    var micro_variation = 1.0;
    if (grass_uses_tufts()) {
        let sprite = wp_sample(blade_detail, noise_sampler, input.uv);
        if (djk_select(sprite.a < tuft_params.values.x, sprite.a >= -tuft_params.values.x, tuft_params.values.x < 0.0)) { discard; }
        albedo = sprite.rgb * (1.0 - pow(input.uv.y, 5.0));
    } else {
        albedo = lerp(grass.base_color.rgb, grass.tip_color.rgb, ease_in_quartic(height_factor));
        albedo *= lerp(0.1, 1.0, height_factor * height_factor);
        albedo = lerp(lerp(grass.base_color.rgb, grass.tip_color.rgb, 0.5) * 0.5, albedo, fog_factor);

        let detail_x = djk_select(input.uv.x, 1.0 - input.uv.x, input.blade_random > 0.5);
        let detail = wp_sample_level(blade_detail, noise_sampler, float2(detail_x, input.uv.y), 0.0).rgb;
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

        if (input.ground_tint.a > 0.5) {

            let near_reference = grass.base_color.rgb * 0.4
                + (grass.tip_color.rgb - grass.base_color.rgb) * (0.1 / 5.0 + 0.9 / 7.0);
            let far_reference = lerp(grass.base_color.rgb, grass.tip_color.rgb, 0.5) * 0.5;
            let reference_albedo = lerp(far_reference, near_reference, fog_factor);
            albedo *= input.ground_tint.rgb / max(reference_albedo, float3(0.001));
        }
    }
    let wetness = clamp(input.baked_light.a, 0.0, 1.0);
    if (wetness > 0.001) {

        let luma = dot(albedo, float3(0.2126, 0.7152, 0.0722));
        let wet_color = max(lerp(float3(luma), albedo, 1.14), float3(0.0)) * 0.74;
        albedo = lerp(albedo, wet_color, wetness);
    }

    albedo = grass_char_albedo(albedo, input.burn);
    let edge_distance = min(input.uv.x, 1.0 - input.uv.x);
    let edge_mask = 1.0 - smoothstep(0.008, 0.085, edge_distance);

    let toward_sun = normalize(grass.sun_direction_strength.xyz);
    let view = normalize(camera.camera_pos_time.xyz - input.world_position);
    let diffuse_factor = pow(4.0, dot(normal, toward_sun)) / 4.0;
    let sss_factor = max(-dot(view, toward_sun), 0.0) * 0.5;

    var shadow_visibility = 1.0;
    if (grass.sun_direction_strength.w > 0.0) {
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
        ambient = float3(grass.relight.y);
    }

    var lit = albedo * (ambient + direct) + edge_transmission;
    if (wetness > 0.001) {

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

