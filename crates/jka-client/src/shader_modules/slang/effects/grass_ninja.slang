// WP06: runtime-composed source candidate: grass_ninja
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
struct CameraUniform {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
};

#ifndef DJK_ENABLE_LEGACY_FOG
#define DJK_ENABLE_LEGACY_FOG 0
#endif
static const bool ENABLE_LEGACY_FOG = DJK_ENABLE_LEGACY_FOG != 0;

struct GrassGlobals {
    float4 sun_direction_strength;
    float4 sun_color;
    float4 base_color;
    float4 tip_color;
    float4 sss_color;
    float4 params;
    float4 weather_wind;
    float4 relight;
    float4 legacy_fog_color_depth;
    float4 legacy_fog_params;
    float4 local_fog_color_depth[256];
};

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
[[vk::binding(0, 1)]] Texture2D<float4> clump_noise : register(t0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> wind_noise : register(t1, space1);
[[vk::binding(2, 1)]] SamplerState noise_sampler : register(s2, space1);
[[vk::binding(3, 1)]] ConstantBuffer<GrassGlobals> grass : register(b3, space1);
[[vk::binding(4, 1)]] Texture2D<float4> blade_detail : register(t4, space1);
[[vk::binding(0, 2)]] Texture2DArray<float> shadow_texture : register(t0, space2);
[[vk::binding(1, 2)]] SamplerComparisonState shadow_sampler : register(s1, space2);
[[vk::binding(2, 2)]] ConstantBuffer<ShadowSettings> shadow_settings : register(b2, space2);
[[vk::binding(7, 2)]] Texture2DArray<float> sky_admission_texture : register(t7, space2);

[[vk::binding(0, 3)]] StructuredBuffer<uint> grass_instances : register(t0, space3);

static const float PI = 3.14159265358979323846;
static const float TAU = 6.28318530717958647692;

struct VertexInput {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] uint blade_index : TEXCOORD2;
};

struct VertexOutput {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world_position : TEXCOORD1;
    [[vk::location(2)]] float3 normal : TEXCOORD2;
    [[vk::location(3)]] float camera_distance_m : TEXCOORD3;
    [[vk::location(4)]] float blade_random : TEXCOORD4;
    [[vk::location(5)]] float3 baked_light : TEXCOORD5;
    [[vk::location(6)]] float4 ground_tint : TEXCOORD6;
    [[vk::location(7)]] nointerpolation uint fog_slot : TEXCOORD7;
    [[vk::location(8)]] nointerpolation float2 blade_tangent : TEXCOORD8;
    [[vk::location(9)]] float2 blade_material_uv : TEXCOORD9;
};

float hash12(float2 x) {
    var p = asuint(x);
    p = uint2(1103515245u) * ((p >> uint2(1u)) ^ p.yx);
    let h32 = 1103515245u * (p.x ^ (p.y >> 3u));
    let n = h32 ^ (h32 >> 16u);
    return float(n) * (1.0 / 4294967295.0);
}

float3 rotate_x(float3 v, float angle) {
    let s = sin(angle);
    let c = cos(angle);
    return float3(v.x, c * v.y - s * v.z, s * v.y + c * v.z);
}

float3 rotate_y(float3 v, float angle) {
    let s = sin(angle);
    let c = cos(angle);
    return float3(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
}

float ease_in_quartic(float x) {
    let a = x * x;
    return a * a;
}

float sample_shadow_map_bevy_hardware(float2 light_local, float depth, int cascade) {
    return shadow_texture.SampleCmpLevelZero(shadow_sampler, float3(light_local, float(cascade)), depth);
}

float sample_shadow_map_bevy_castano(float2 light_local, float depth, int cascade) {
    let shadow_map_size = float2(djk_dimensions(shadow_texture));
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
    if ((clip.w <= 0.0)) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    let uv = float2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if ((uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || ndc.z <= 0.0 || ndc.z >= 1.0)) {
        return 1.0;
    }
    let light_direction = normalize(shadow_settings.light_direction_enabled.xyz);
    let receiver_normal = normalize(normal);
    let slope = 1.0 - max(dot(receiver_normal, -light_direction), 0.0);
    let bias = shadow_settings.params.y * (1.0 + slope * 4.0);
    let texel = 1.0 / max(shadow_settings.params.x, 1.0);
    var visibility = 0.0;
    for (int y = -1; y <= 1; y += 1) {
        for (int x = -1; x <= 1; x += 1) {
            let offset = float2(float(x), float(y)) * texel;
            visibility += shadow_texture.SampleCmp(shadow_sampler, float3(uv + offset, float(cascade)), ndc.z - bias);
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
    if ((clip.w <= 0.0)) { return 1.0; }
    let ndc = clip.xyz / clip.w;
    if ((any(ndc.xy < float2(-1.0)) || ndc.z < 0.0 || any(ndc > float3(1.0)))) { return 1.0; }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    if ((shadow_settings.params.w > 1.5)) {
        return sample_shadow_map_bevy_castano(uv, ndc.z, cascade+5);
    }
    return min(sample_shadow_map_bevy_castano(uv, ndc.z, cascade), sample_shadow_map_bevy_castano(uv, ndc.z, cascade+5));
}

float shader_sun_sky_admission(float3 world_position, int cascade) {
    if ((shadow_settings.params.w > 1.5)) { return 1.0; }
    let mode = shadow_settings.camera_forward.w;
    if ((mode < 0.5)) {
        return 1.0;
    }
    let clip = mul(shadow_settings.view_proj[uint(cascade)], float4(world_position, 1.0));
    if ((clip.w <= 0.0)) {
        return 0.0;
    }
    let ndc = clip.xyz / clip.w;
    
    if ((any(abs(ndc.xy) > float2(1.0)))) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5, -0.5) + float2(0.5, 0.5);
    let dims = int2(djk_dimensions(sky_admission_texture));
    let pixel = clamp(int2(uv * float2(dims)), int2(0), dims - int2(1));
    let sky_depth = sky_admission_texture.Load(int4(pixel, cascade, 0));
    let bevy_mode = shadow_settings.params.w > 0.5;
    let clear_depth = djk_select(1.0, 0.0, bevy_mode);
    if ((abs(sky_depth - clear_depth) < 0.000001)) {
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
    if ((camera.render_flags.x != 0u || shadow_settings.light_direction_enabled.w < 0.5)) {
        return 1.0;
    }
    let camera_depth = max(dot(world_position - camera.camera_pos_time.xyz, normalize(shadow_settings.camera_forward.xyz)), 0.0);
    let bevy_mode = shadow_settings.params.w > 0.5;
    let cascade_count = int(shadow_settings.bevy_params.w + 0.5);
    var cascade = 0;
    if ((camera_depth > shadow_settings.split_depths.x)) { cascade = 1; }
    if ((camera_depth > shadow_settings.split_depths.y)) { cascade = 2; }
    if ((camera_depth > shadow_settings.split_depths.z)) { cascade = 3; }
    if ((cascade >= cascade_count || camera_depth > shadow_settings.split_depths[uint(cascade)])) { return 1.0; }

    if ((bevy_mode)) {
        var visibility = sample_cascade_shadow_bevy(world_position, normal, cascade);
        let next_cascade = cascade + 1;
        if ((next_cascade < cascade_count)) {
            let this_far_bound = shadow_settings.split_depths[uint(cascade)];
            let next_near_bound = (1.0 - shadow_settings.bevy_params.z) * this_far_bound;
            if ((camera_depth >= next_near_bound)) {
                let next_visibility = sample_cascade_shadow_bevy(world_position, normal, next_cascade);
                visibility = lerp(visibility, next_visibility, (camera_depth - next_near_bound) / (this_far_bound - next_near_bound));
            }
        }
        return visibility * shader_sun_sky_admission(world_position, cascade);
    }

    var visibility = sample_cascade_shadow_legacy(world_position, normal, cascade);
    if ((cascade < 2 && cascade + 1 < cascade_count)) {
        let split = shadow_settings.split_depths[uint(cascade)];
        let blend_width = max(split * 0.08, 64.0);
        let blend = smoothstep(split - blend_width, split, camera_depth);
        if ((blend > 0.0)) {
            let next_visibility = sample_cascade_shadow_legacy(world_position, normal, cascade + 1);
            visibility = lerp(visibility, next_visibility, blend);
        }
    }
    return visibility * shader_sun_sky_admission(world_position, cascade);
}

struct LoadedGrassInstance {
    float3 position;
    float height;
    float4 baked_light;
    float4 ground_tint;
    float3 clump_values;
    uint fog_slot;
};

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

    let crushed_factor = 1.0;
    let turn_angle_base = (lerp(-0.15, 0.15, hash0) + clump2 * clumping_factor) * TAU;
    let advected_root = root_m3.xz - wind_advection_offset;
    let direction_noise = wind_noise.SampleLevel(noise_sampler, advected_root.yx * 0.005, 0.0).x;
    let local_world_angle = prevailing_world_angle + (direction_noise * 2.0 - 1.0) * (PI / 6.0);

    let wind_direction = 0.5 * PI - local_world_angle;
    var wind_strength = lerp(
        0.25,
        1.0,
        wind_noise.SampleLevel(noise_sampler, advected_root * 0.025, 0.0).x) * crushed_factor;
    wind_strength *= wind_strength;
    wind_strength = min(wind_strength * lerp(0.6, 0.7, hash1) * wind_speed, 1.0);
    let turn_angle = lerp(turn_angle_base, wind_direction, wind_strength);

    let bend_angle_base = lerp(0.12, 0.25, hash1 + height_offset * 0.1) * PI * height_factor;
    let turbulence_time = time + height_factor * height_factor * 0.25;
    let turbulence_root = root_m3.xz
        - base_wind_dir * max(grass.weather_wind.x, 0.0) * turbulence_time;
    var wind_strength_turbulence = lerp(
        0.25,
        1.0,
        wind_noise.SampleLevel(noise_sampler, turbulence_root * 0.025, 0.0).x);
    wind_strength_turbulence *= wind_strength_turbulence;
    wind_strength_turbulence *= lerp(0.16, 0.25 * hash0, clump1) * PI * min(wind_speed, 1.0);
    let bend_angle = lerp(0.45 * PI, bend_angle_base + wind_strength_turbulence, crushed_factor);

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
    vertex_m += ninja_grass_offset(height_factor, wind_strength_turbulence, float2(sin_turn, cos_turn)) * world_scale;

    let world_position = root_world + vertex_m / world_scale;
    VertexOutput djk_out = (VertexOutput)0;
    djk_out.position = mul(camera.view_proj, float4(world_position, 1.0));
    djk_out.uv = input.uv;
    djk_out.world_position = world_position;
    djk_out.normal = blade_normal;

    djk_out.camera_distance_m = camera_distance_m;
    djk_out.blade_random = hash1;
    djk_out.baked_light = instance.baked_light.rgb;
    djk_out.ground_tint = instance.ground_tint;
    djk_out.fog_slot = instance.fog_slot;
    djk_out.blade_tangent = float2(cos_turn, -sin_turn);
 djk_out.blade_material_uv = ninja_grass_uv(input.uv, djk_out.blade_random);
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
    if ((!ENABLE_LEGACY_FOG)) {
        return rgb;
    }
    if ((fog_slot != 0u)) {
        let local_fog = grass.local_fog_color_depth[min(fog_slot, 255u)];
        if ((local_fog.a > 0.0)) {
            let radial = distance(world_position, camera.camera_pos_time.xyz)
                / max(local_fog.a, 0.001);
            let amount = clamp(radial * grass.legacy_fog_params.z, 0.0, 1.0);
            return lerp(rgb, grass_legacy_authored_fog_color(local_fog.rgb), amount);
        }
    }
    let mode = grass.legacy_fog_params.x;
    if ((mode < 0.5)) {
        return rgb;
    }
    let authored_depth = max(grass.legacy_fog_color_depth.a, 0.001);
    let scale = grass.legacy_fog_params.y;
    var amount = 0.0;
    if ((mode < 1.5)) {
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
    var albedo = lerp(grass.base_color.rgb, grass.tip_color.rgb, ease_in_quartic(height_factor));
    albedo *= lerp(0.1, 1.0, height_factor * height_factor);
    albedo = lerp(
        lerp(grass.base_color.rgb, grass.tip_color.rgb, 0.5) * 0.5,
        albedo,
        fog_factor);

    let detail_x = djk_select(input.uv.x, 1.0 - input.uv.x, input.blade_random > 0.5);
    let detail = blade_detail.SampleLevel(noise_sampler, float2(detail_x, input.uv.y), 0.0).rgb;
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

    let edge_distance = min(input.uv.x, 1.0 - input.uv.x);
    let edge_mask = 1.0 - smoothstep(0.008, 0.085, edge_distance);

    let toward_sun = normalize(grass.sun_direction_strength.xyz);
    let view = normalize(camera.camera_pos_time.xyz - input.world_position);
    let diffuse_factor = pow(4.0, dot(normal, toward_sun)) / 4.0;
    let sss_factor = max(-dot(view, toward_sun), 0.0) * 0.5;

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
    if ((grass.relight.x > 0.5)) {
        
        ambient = baked * 0.52;
    }
    if ((grass.relight.x > 2.5)) {
        ambient = float3(grass.relight.y);
    }

    let lit = albedo * (ambient + direct) + edge_transmission;
    return float4(apply_grass_legacy_fog(lit, input.world_position, input.fog_slot), 1.0);
}

[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
    return float4(0.0, 1.0, 0.0, 1.0);
}

[[vk::binding(8, 1)]] Texture2D<float4> ninja_grass_wpo_mask : register(t8, space1);
[[vk::binding(9, 1)]] SamplerState ninja_grass_clamp : register(s9, space1);

float3 ninja_grass_offset(float height, float weather_bend, float2 wind_heading) {

    let mask_v = lerp(255.5 / 256.0, 0.5 / 256.0, clamp(height, 0.0, 1.0));
    let mask = ninja_grass_wpo_mask.SampleLevel(ninja_grass_clamp, float2(0.5, mask_v), 0.0).r;

    let planar = clamp(wind_heading * (weather_bend * 4.0), float2(-2.0), float2(2.0));
    let vertical = clamp(pow(abs(weather_bend), 1.0) * 0.0, -10.0, 10.0);
    return float3(planar.x, vertical, planar.y) * (mask * 30.0 / 2.54);
}

[[vk::binding(5, 1)]] Texture2D<float4> ninja_grass_albedo : register(t5, space1);
[[vk::binding(6, 1)]] Texture2D<float4> ninja_grass_normal : register(t6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> ninja_grass_roughness : register(t7, space1);
[[vk::binding(10, 1)]] Texture2D<float4> ninja_grass_color_noise : register(t10, space1);

float2 ninja_grass_uv(float2 blade_uv, float blade_seed) {
    float columns[8] = {4.0, 9.0, 11.0, 13.0, 16.0, 19.0, 25.0, 29.0};
    let index = min(uint(blade_seed * 8.0), 7u);
    return float2((columns[index] + blade_uv.x) / 32.0, blade_uv.y);
}

float3 ninja_grass_hue_shift(float3 rgb) {
    
    let high = max(max(rgb.r, rgb.g), rgb.b);
    let low = min(min(rgb.r, rgb.g), rgb.b);
    let span = high - low;
    let divisor = max(span, 1.0e-6);
    let hue_gb = djk_select((rgb.r - rgb.g) / divisor + 4.0, (rgb.b - rgb.r) / divisor + 2.0, rgb.g == high);
    let hue = djk_select(hue_gb, (rgb.g - rgb.b) / divisor, rgb.r == high);
    let shifted = hue / 6.0 - 0.05;
    let waves = abs(frac(float3(shifted) + float3(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0);
    return float3(low) + span * clamp(waves - 1.0, float3(0.0), float3(1.0));
}

[shader("fragment")]
float4 fs_ninja(VertexOutput input, bool front : SV_IsFrontFace) : SV_Target0 {
    let uv = input.blade_material_uv;
    let albedo = ninja_grass_albedo.Sample(ninja_grass_clamp, uv).rgb;
    let normal_xy = ninja_grass_normal.Sample(ninja_grass_clamp, uv).rg * 2.0 - 1.0;
    let normal_z = sqrt(max(1.0 - dot(normal_xy, normal_xy), 0.0));
    let roughness_map = ninja_grass_roughness.Sample(ninja_grass_clamp, uv).r;

    let shaded_albedo = ninja_grass_hue_shift(albedo) + float3(0.031094, 0.031723, 0.011480);
    let color_noise = ninja_grass_color_noise.Sample(noise_sampler, input.world_position.xz * (2.54 * 0.0002)).r;
    let base_color = shaded_albedo * ((color_noise + 0.5) * 1.5);
    let emissive = shaded_albedo * 0.15;

    let geometric = normalize(input.normal);
    let tangent = float3(input.blade_tangent.x, 0.0, input.blade_tangent.y);
    let bitangent = cross(tangent, geometric);
    let normal = normalize(tangent * normal_xy.x + bitangent * normal_xy.y + geometric * normal_z)
        * djk_select(-1.0, 1.0, front);
    let light_dir = normalize(grass.sun_direction_strength.xyz);
    let eye_offset = camera.camera_pos_time.xyz - input.world_position;
    let view = eye_offset * rsqrt(max(dot(eye_offset, eye_offset), 1.0e-6));
    let ndotl = dot(normal, light_dir);
    let diffuse = max(ndotl, 0.0);

    var visibility = 1.0;
    if ((grass.sun_direction_strength.w > 0.0)) {
        let bias_normal = djk_select(-geometric, geometric, dot(geometric, light_dir) >= 0.0);
        visibility = cascaded_shadow_visibility(input.world_position, bias_normal);
    }
    let sun = grass.sun_color.rgb * grass.sun_direction_strength.w;
    let direct = sun * lerp(1.0, visibility, clamp(shadow_settings.params.z, 0.0, 1.0));
    let baked = clamp(input.baked_light.rgb, float3(0.0), float3(1.0));
    let ambient = baked * 0.44 + float3(0.08);

    let roughness = clamp(0.2 * roughness_map / 0.687, 0.045, 1.0);
    let alpha = roughness * roughness;
    let a2 = alpha * alpha;
    let half_sum = light_dir + view;
    let halfway = half_sum * rsqrt(max(dot(half_sum, half_sum), 1.0e-6));
    let noh = clamp(dot(normal, halfway), 0.0, 1.0);
    let nov = clamp(dot(normal, view), 0.0, 1.0);
    let distribution_denominator = 1.0 + (a2 - 1.0) * noh * noh;
    let distribution = a2 / (PI * distribution_denominator * distribution_denominator);
    let geometry = 0.5 / max(lerp(2.0 * nov * diffuse, nov + diffuse, alpha), 1.0e-5);
    let fresnel_base = 1.0 - clamp(dot(view, halfway), 0.0, 1.0);
    
    let fresnel = 0.04 + 0.96 * pow(fresnel_base, 5.0);
    let specular = distribution * geometry * fresnel * diffuse;

    let in_scatter = pow(clamp(dot(light_dir, -view), 0.0, 1.0), 12.0) * 0.1;
    let wrapped = pow(clamp((ndotl + 0.5) / 1.5, 0.0, 1.0), 1.5) * (2.5 / 1.5);
    let transmission = float3(1.0, 0.703061, 0.300000)
        * lerp(wrapped / (2.0 * PI), 1.0, in_scatter) * sun * visibility;

    let lit = base_color * (ambient + direct * (diffuse / PI)) + direct * specular + emissive + transmission;
    return float4(apply_grass_legacy_fog(lit, input.world_position, input.fog_slot), 1.0);
}
