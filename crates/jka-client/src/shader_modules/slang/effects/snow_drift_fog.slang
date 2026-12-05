// WP06: runtime-composed source candidate: snow_drift_fog
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
static const uint FROXEL_X = 80u;
static const uint FROXEL_Y = 45u;
static const uint FROXEL_Z = 48u;
static const float FROXEL_NEAR = 4.0;
static const float FROXEL_FAR = 16384.0;
static const uint CLUSTER_X = 16u;
static const uint CLUSTER_Y = 9u;
static const uint CLUSTER_Z = 24u;
static const float CLUSTER_NEAR = 1.0;
static const float CLUSTER_FAR = 65536.0;
static const float LOCAL_SHADOW_NEAR = 4.0;
static const float JKA_TO_GODOT_METERS = 1.0 / 64.0;

struct LocalFogVolume {
    float4 mins;
    float4 maxs;
    float4 color_depth;
};

struct FroxelSettings {
    column_major float4x4 inv_view_proj;
    float4 camera_pos_time;
    float4 sun_direction_enabled;
    float4 sun_color_intensity;
    float4 fog_params;
    float4 fog_color_anisotropy;
    float4 rain_params;
    float4 rain_occlusion;
    float4 rain_wind;
    column_major float4x4 shadow_view_proj[4];
    float4 split_depths;
    float4 shadow_params;
    uint4 grid;
    uint4 local_fog_count;
    LocalFogVolume local_fogs[16];
};

struct PointLight {
    float4 position_radius;
    float4 color_intensity;
    float4 emitter;
    float4 shape;
    float4 shadow;
};

struct ClusterRecord {
    uint count;
    uint indices[32];
};

struct LightingSettings {
    uint4 values;
    uint4 local_shadows;
    uint4 feature_flags;
    float4 map_ambient;
    float4 map_minlight;
};

[[vk::binding(0, 0)]] ConstantBuffer<FroxelSettings> settings : register(b0, space0);
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> integrated_fog : register(u1, space0);
[[vk::binding(2, 0)]] Texture2DArray<float> shadow_texture : register(t2, space0);
[[vk::binding(3, 0)]] StructuredBuffer<PointLight> dynamic_lights : register(t3, space0);
[[vk::binding(4, 0)]] StructuredBuffer<ClusterRecord> light_clusters : register(t4, space0);
[[vk::binding(5, 0)]] ConstantBuffer<LightingSettings> lighting_settings : register(b5, space0);
[[vk::binding(6, 0)]] TextureCubeArray<float> local_shadow_texture : register(t6, space0);
[[vk::binding(7, 0)]] SamplerComparisonState local_shadow_sampler : register(s7, space0);
[[vk::binding(8, 0)]] Texture2D<float4> rain_occlusion_height : register(t8, space0);
[[vk::binding(9, 0)]] Texture2D<float4> wind_noise : register(t9, space0);
[[vk::binding(10, 0)]] SamplerState wind_noise_sampler : register(s10, space0);
[[vk::binding(11, 0)]] Texture2DArray<float> sky_admission_texture : register(t11, space0);

float3 world_ray(float2 uv) {
    
    let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var world_far = mul(settings.inv_view_proj, ndc);
    world_far = world_far / max(abs(world_far.w), 1e-6);
    return normalize(world_far.xyz - settings.camera_pos_time.xyz);
}

float slice_edge(uint slice_plus_one) {
    let z = float(slice_plus_one) / float(FROXEL_Z);
    return FROXEL_NEAR * pow(FROXEL_FAR / FROXEL_NEAR, z);
}

float phase_henyey_greenstein(float cos_theta, float g) {
    let g2 = g * g;
    let denominator = pow(max(1.0 + g2 - 2.0 * g * cos_theta, 1e-4), 1.5);
    return (1.0 - g2) / denominator;
}

float shadow_visibility(float3 world, float camera_depth) {
    if ((settings.shadow_params.z < 0.5)) {
        return 1.0;
    }
    var cascade = 0u;
    if ((camera_depth > settings.split_depths.x)) { cascade = 1u; }
    if ((camera_depth > settings.split_depths.y)) { cascade = 2u; }
    if ((camera_depth > settings.split_depths.z)) {
        if ((settings.shadow_params.w < 0.5)) { return 1.0; }
        cascade = 3u;
    }
    if ((camera_depth > settings.split_depths[cascade])) { return 1.0; }
    let clip = mul(settings.shadow_view_proj[cascade], float4(world, 1.0));
    if ((clip.w <= 0.0)) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = float2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if ((
        uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0
        || ndc.z <= 0.0 || ndc.z >= 1.0
    )) {
        return 1.0;
    }
    let map_size = max(int(settings.shadow_params.x), 1);
    let pixel = int2(
        clamp(int(uv.x * float(map_size)), 0, map_size - 1),
        clamp(int(uv.y * float(map_size)), 0, map_size - 1)
    );
    var stored_depth = shadow_texture.Load(int4(pixel, int(cascade), 0));
    if ((settings.shadow_params.w > 0.5 && djk_layers(shadow_texture) >= 9u)) { stored_depth = max(stored_depth,shadow_texture.Load(int4(pixel, int(cascade)+5, 0))); }
    if ((settings.grid.w > 0u)) {
        let sky_depth = sky_admission_texture.Load(int4(pixel, int(cascade), 0));
        let reverse_z = settings.shadow_params.w > 0.5;
        let clear_depth = djk_select(1.0, 0.0, reverse_z);
        if ((abs(sky_depth - clear_depth) < 0.000001)) {
            return 0.0;
        }
        let receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
        let epsilon = 0.0005;
        let admitted = djk_select(
            sky_depth <= receiver_depth + epsilon,
            sky_depth >= receiver_depth - epsilon,
            reverse_z
        );
        if ((!admitted)) {
            return 0.0;
        }
    }
    if ((settings.shadow_params.w > 0.5)) {
        return djk_select(0.18, 1.0, ndc.z >= stored_depth);
    }
    return djk_select(0.18, 1.0, ndc.z - settings.shadow_params.y <= stored_depth);
}

ClusterRecord cluster_for_froxel(uint3 gid, float camera_depth) {
    let tile_x = min(gid.x * CLUSTER_X / FROXEL_X, CLUSTER_X - 1u);
    let tile_y = min(gid.y * CLUSTER_Y / FROXEL_Y, CLUSTER_Y - 1u);
    let depth = max(camera_depth, CLUSTER_NEAR);
    let z_fraction = clamp(
        log(depth / CLUSTER_NEAR) / log(CLUSTER_FAR / CLUSTER_NEAR),
        0.0,
        0.999999
    );
    let slice = min(uint(z_fraction * float(CLUSTER_Z)), CLUSTER_Z - 1u);
    let index = slice * CLUSTER_X * CLUSTER_Y + tile_y * CLUSTER_X + tile_x;
    return light_clusters[index];
}

float local_shadow_visibility(PointLight light, float3 world) {
    if ((lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5)) {
        return 1.0;
    }
    let from_light = world - light.position_radius.xyz;
    let radial_distance = length(from_light);
    let far_plane = max(light.position_radius.w, LOCAL_SHADOW_NEAR + 1.0);
    if ((radial_distance <= LOCAL_SHADOW_NEAR || radial_distance >= far_plane)) {
        return 1.0;
    }
    let abs_delta = abs(from_light);
    let major_distance = max(max(abs_delta.x, abs_delta.y), abs_delta.z);
    if ((major_distance <= LOCAL_SHADOW_NEAR)) {
        return 1.0;
    }
    let depth_ref = far_plane / (far_plane - LOCAL_SHADOW_NEAR)
        - (far_plane * LOCAL_SHADOW_NEAR)
            / ((far_plane - LOCAL_SHADOW_NEAR) * major_distance);
    let shadow_index = uint(light.shadow.x - 1.0);

    return local_shadow_texture.SampleCmpLevelZero(local_shadow_sampler, float4(normalize(from_light), float(shadow_index)), depth_ref - 0.0018);
}

float local_light_attenuation(PointLight light, float distance_to_light) {
    let radius = max(light.position_radius.w, 1.0);
    if ((light.shadow.y < 0.0)) {
        
        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    if ((light.shadow.y > 1.5)) {
        let safe_distance = max(distance_to_light, 16.0);
        let reference_distance = max(radius * 0.25, 24.0);
        return min((reference_distance * reference_distance) / (safe_distance * safe_distance), 1.0)
            * edge;
    }
    if ((light.shadow.y > 0.5)) {
        return edge;
    }
    return edge * edge;
}

float emitter_visibility(PointLight light, float3 direction_to_light) {

    if ((light.shadow.w >= 0.5 && light.emitter.w > 2.5)) {
        let cone_cos = dot(normalize(light.emitter.xyz), -direction_to_light);
        let inner = clamp(light.shape.x, -1.0, 1.0);
        let outer = clamp(light.shape.y, -1.0, inner);
        if ((inner - outer <= 1.0e-5)) {
            return djk_select(0.0, 1.0, cone_cos >= inner);
        }
        return smoothstep(outer, inner, cone_cos);
    }
    if ((light.emitter.w < 0.5)) {
        return 1.0;
    }
    let facing = dot(normalize(light.emitter.xyz), -direction_to_light);
    if ((light.emitter.w > 1.5)) {
        return abs(facing);
    }
    return max(facing, 0.0);
}

float precipitation_exposure(float3 world) {
    if ((settings.rain_params.x <= 0.5 && settings.rain_params.w <= 0.001)) {
        return 0.0;
    }
    if ((settings.rain_occlusion.z <= 0.0 || settings.rain_occlusion.w <= 0.0)) {
        return 1.0;
    }
    let dimensions_u = djk_dimensions(rain_occlusion_height, 0);
    if ((dimensions_u.x == 0u || dimensions_u.y == 0u)) {
        return 1.0;
    }
    let dimensions = float2(float(dimensions_u.x), float(dimensions_u.y));
    let uv = (world.xz - settings.rain_occlusion.xy) * settings.rain_occlusion.zw;
    if ((any(uv <= float2(0.0)) || any(uv >= float2(1.0)))) {
        return 1.0;
    }
    let pixel_f = uv * dimensions;
    let pixel = int2(
        clamp(int(pixel_f.x), 0, int(dimensions_u.x) - 1),
        clamp(int(pixel_f.y), 0, int(dimensions_u.y) - 1)
    );
    let cover_y = rain_occlusion_height.Load(int3(pixel, 0)).x;
    if ((cover_y <= -1.0e19)) {
        return 1.0;
    }

    let shelter = smoothstep(6.0, 30.0, cover_y - world.y);
    return 1.0 - shelter;
}

float2 weather_wind_offset_jka(float time) {
    return settings.rain_wind.xy * time;
}

float rain_gust_strength(float3 world) {

    let root_m = world.xz * JKA_TO_GODOT_METERS;
    let advected_root = root_m
        - weather_wind_offset_jka(settings.camera_pos_time.w) * JKA_TO_GODOT_METERS;
    let strength_noise = wind_noise.SampleLevel(wind_noise_sampler, advected_root * 0.025, 0.0).x;
    var strength = lerp(0.25, 1.0, strength_noise);
    return strength * strength;
}

float fog_wind_density(float3 world) {

    let wind_speed = length(settings.rain_wind.xy);
    if ((wind_speed <= 0.001)) {
        return 1.0;
    }

    let root_m = world.xz * JKA_TO_GODOT_METERS;
    let advected_root = root_m
        - weather_wind_offset_jka(settings.camera_pos_time.w) * JKA_TO_GODOT_METERS;
    let broad_noise = wind_noise.SampleLevel(wind_noise_sampler, advected_root * 0.0125, 0.0).x;

    let wind_response = smoothstep(24.0, 180.0, wind_speed);
    let moving_density = lerp(0.90, 1.10, broad_noise);
    return lerp(1.0, moving_density, wind_response);
}

float2 fog_ray_box(float3 origin, float3 ray, float3 mins, float3 maxs) {
    var enter = 0.0;
    var leave = 1.0e30;
    for (var axis = 0u; axis < 3u; axis = axis + 1u) {
        let d = ray[axis];
        if ((abs(d) < 1.0e-6)) {
            if ((origin[axis] < mins[axis] || origin[axis] > maxs[axis])) {
                return float2(1.0, 0.0);
            }
        } else {
            let t0 = (mins[axis] - origin[axis]) / d;
            let t1 = (maxs[axis] - origin[axis]) / d;
            enter = max(enter, min(t0, t1));
            leave = min(leave, max(t0, t1));
        }
    }
    return float2(enter, leave);
}

float4 local_fog_segment(float3 ray, float near, float far) {
    if ((settings.local_fog_count.x == 0u)) { return float4(0.0); }
    var result = float4(0.0);
    let origin = settings.camera_pos_time.xyz;
    for (var index = 0u; index < min(settings.local_fog_count.x, 16u); index = index + 1u) {
        let fog = settings.local_fogs[index];
        let bounds = fog_ray_box(origin, ray, fog.mins.xyz, fog.maxs.xyz);
        if ((bounds.y <= bounds.x || bounds.x >= far)) { continue; }
        let start = max(bounds.x, 0.0);
        let left = clamp(near - start, 0.0, max(bounds.y - start, 0.0));
        let right = clamp(far - start, 0.0, max(bounds.y - start, 0.0));
        if ((right <= left)) { continue; }
        let depth = max(fog.color_depth.w, 1.0);
        let scale = max(settings.fog_params.y, 0.0);
        let a0 = clamp(sqrt(clamp(left / depth, 0.0, 1.0)) * scale, 0.0, 0.996);
        let a1 = clamp(sqrt(clamp(right / depth, 0.0, 1.0)) * scale, 0.0, 0.996);
        let tau = max(log(max(1.0 - a0, 0.004)) - log(max(1.0 - a1, 0.004)), 0.0);
        result += float4(fog.color_depth.rgb * tau, tau);
    }
    return result;
}

float rain_segment_extinction(float3 world, float midpoint_depth, float segment_length, float remaining_optical_depth) {
    if ((settings.rain_params.x <= 0.5 || remaining_optical_depth <= 0.0)) {
        return 0.0;
    }
    let intensity = clamp(settings.rain_params.y, 0.0, 1.0);
    let haze_strength = clamp(settings.rain_params.z, 0.0, 1.0);
    if ((haze_strength <= 0.001)) {
        return 0.0;
    }
    let heavy = smoothstep(0.72, 1.0, intensity);
    let haze_start = lerp(768.0, 620.0, heavy);

    let distance_ramp = smoothstep(haze_start - 160.0, haze_start + 220.0, midpoint_depth);
    if ((distance_ramp <= 0.001)) {
        return 0.0;
    }
    let exposure = precipitation_exposure(world);
    if ((exposure <= 0.001)) {
        return 0.0;
    }
    let base_density = lerp(0.000110, 0.000335, intensity)
        * lerp(1.0, 1.34, heavy)
        * haze_strength;
    let gust = rain_gust_strength(world);

    let gust_density = lerp(0.82, 1.18, gust);
    let raw = base_density * distance_ramp * exposure * gust_density * segment_length;
    return min(raw, remaining_optical_depth);
}

float rain_max_optical_depth() {
    if ((settings.rain_params.x <= 0.5)) {
        return 0.0;
    }
    let intensity = clamp(settings.rain_params.y, 0.0, 1.0);
    let haze_strength = clamp(settings.rain_params.z, 0.0, 1.0);
    let heavy = smoothstep(0.72, 1.0, intensity);

    let maximum = clamp(
        lerp(0.31, 0.74, intensity) * lerp(1.0, 1.10, heavy) * haze_strength,
        0.0,
        0.94
    );
    return -log(max(1.0 - maximum, 1.0e-4));
}

float snow_segment_extinction(float3 world, float midpoint_depth, float segment_length, float remaining_optical_depth) {
    let clouds = clamp(settings.rain_params.w, 0.0, 5.0);
    if ((clouds <= 0.001 || remaining_optical_depth <= 0.0)) {
        return 0.0;
    }

    let density_scale = sqrt(clouds);
    let distance_ramp = smoothstep(410.0, 760.0, midpoint_depth);
    if ((distance_ramp <= 0.001)) {
        return 0.0;
    }
    let exposure = precipitation_exposure(world);
    if ((exposure <= 0.001)) {
        return 0.0;
    }

    let base_density = 0.000145 * density_scale;
    let raw = base_density * distance_ramp * exposure * segment_length;
    return min(raw, remaining_optical_depth);
}

float snow_max_optical_depth() {
    let clouds = clamp(settings.rain_params.w, 0.0, 5.0);
    if ((clouds <= 0.001)) {
        return 0.0;
    }

    let maximum = clamp(0.40 + 0.105 * (clouds - 1.0), 0.0, 0.78);
    return -log(max(1.0 - maximum, 1.0e-4));
}

float3 local_light_scattering(uint3 gid, float3 world, float camera_depth, float3 view_ray, float3 fog_color, float g) {
    if ((lighting_settings.values.x == 0u || lighting_settings.values.y == 0u
        || (lighting_settings.feature_flags.x == 0u && (lighting_settings.feature_flags.z & 0xffu) == 0u))) {
        return float3(0.0);
    }
    let cluster = cluster_for_froxel(gid, camera_depth);
    var result = float3(0.0);
    let count = min(cluster.count, 32u);
    for (var i = 0u; i < count; i = i + 1u) {
        let light_index = cluster.indices[i];
        if ((light_index >= lighting_settings.values.y || light_index >= djk_count_dynamic_lights())) {
            continue;
        }
        let light = dynamic_lights[light_index];
        if ((light.shape.w < -0.5)) {continue;}
        if ((light.shadow.y > 0.5)) {

            continue;
        }
        let to_light = light.position_radius.xyz - world;
        let distance_to_light = length(to_light);
        let radius = max(light.position_radius.w, 1.0);
        if ((distance_to_light <= 0.001 || distance_to_light >= radius)) {
            continue;
        }
        let direction_to_light = to_light / distance_to_light;
        let attenuation = local_light_attenuation(light, distance_to_light);
        let emission_visibility = emitter_visibility(light, direction_to_light);
        let phase = phase_henyey_greenstein(dot(view_ray, direction_to_light), g);
        let visibility = local_shadow_visibility(light, world);

        let intensity = clamp(light.color_intensity.a / 300.0, 0.0, 4.0);
        result += fog_color
            * light.color_intensity.rgb
            * intensity
            * attenuation
            * emission_visibility
            * phase
            * visibility
            * 0.16;
    }
    return result;
}

[shader("compute")]
[numthreads(8,8,1)]
void cs_main(uint3 gid : SV_DispatchThreadID) {
    if ((gid.x >= FROXEL_X || gid.y >= FROXEL_Y)) {
        return;
    }

    let uv = float2(
        (float(gid.x) + 0.5) / float(FROXEL_X),
        (float(gid.y) + 0.5) / float(FROXEL_Y)
    );
    let ray = world_ray(uv);
    let sun_direction = normalize(settings.sun_direction_enabled.xyz);
    let sun_color = settings.sun_color_intensity.rgb;
    let sun_intensity = clamp(settings.sun_color_intensity.w / 250.0, 0.0, 2.0);
    let g = clamp(settings.fog_color_anisotropy.w, -0.85, 0.85);
    let phase = phase_henyey_greenstein(dot(ray, -sun_direction), g);
    let fog_color = settings.fog_color_anisotropy.rgb;

    let density_or_authored_scale = max(settings.fog_params.x, 0.0);
    let height_falloff = max(settings.fog_params.y, 0.0);
    let height_offset = settings.fog_params.z;

    let authored_depth = max(settings.fog_params.w, 0.0);
    let camera_forward = world_ray(float2(0.5, 0.5));
    let ray_forward_scale = max(dot(ray, camera_forward), 0.0);
    let ninja_ray = ninja_fog_ray_bounds(settings.camera_pos_time.xyz, ray);

    var transmittance = 1.0;
    var scattering = float3(0.0);
    var previous_depth = FROXEL_NEAR;
    var rain_optical_depth = 0.0;
    let rain_optical_depth_limit = rain_max_optical_depth();
    var snow_optical_depth = 0.0;
    let snow_optical_depth_limit = snow_max_optical_depth();

    for (var slice = 0u; slice < FROXEL_Z; slice = slice + 1u) {
        let current_depth = slice_edge(slice + 1u);
        let midpoint_depth = 0.5 * (previous_depth + current_depth);
        let segment_length = current_depth - previous_depth;
        let world = settings.camera_pos_time.xyz + ray * midpoint_depth;
        var fog_extinction = 0.0;
        if ((density_or_authored_scale > 1.0e-7)) {
            let wind_density = fog_wind_density(world);
            if ((authored_depth > 0.001)) {

                let previous_forward = previous_depth * ray_forward_scale;
                let current_forward = current_depth * ray_forward_scale;
                let inv_depth2 = 1.0 / max(authored_depth * authored_depth, 1e-6);
                fog_extinction = 5.5412635
                    * density_or_authored_scale
                    * max(
                        current_forward * current_forward
                            - previous_forward * previous_forward,
                        0.0
                    )
                    * inv_depth2
                    * wind_density;
            } else {
                let height_density = clamp(exp(-(world.y + height_offset) * height_falloff), 0.20, 2.5);
                let density = density_or_authored_scale * height_density * wind_density;
                fog_extinction = density * segment_length;
            }
        }

        let local_fog = local_fog_segment(ray, previous_depth, current_depth);
        fog_extinction += local_fog.w;

        let rain_extinction = rain_segment_extinction(
            world,
            midpoint_depth,
            segment_length,
            max(rain_optical_depth_limit - rain_optical_depth, 0.0)
        );
        rain_optical_depth += rain_extinction;
        let snow_extinction = snow_segment_extinction(
            world,
            midpoint_depth,
            segment_length,
            max(snow_optical_depth_limit - snow_optical_depth, 0.0)
        );
        snow_optical_depth += snow_extinction;
        let ninja = ninja_fog_segment(ray, ninja_ray, previous_depth, current_depth, sun_direction, camera_forward, world_ray(uv + float2(1.0 / float(FROXEL_X), 0.0)), world_ray(uv + float2(0.0, 1.0 / float(FROXEL_Y))));
        let snowdust = ninja_snow_dust_segment(ray, previous_depth, current_depth);
        let extinction = fog_extinction + rain_extinction + snow_extinction + ninja.optical_depth + snowdust.optical_depth;
        let step_transmittance = exp(-extinction);

        var direct_visibility = 1.0;
        if ((settings.sun_direction_enabled.w > 0.5)) {
            direct_visibility = shadow_visibility(world, midpoint_depth);
        }
        let rain_color = lerp(
            float3(0.39, 0.47, 0.57),
            max(sun_color, float3(0.04)),
            0.30
        );

        let snow_color = lerp(
            float3(0.78, 0.84, 0.91),
            max(sun_color, float3(0.16)),
            0.42
        );
        var medium_color = fog_color;
        if ((extinction > 1.0e-7)) {
            medium_color = (
                fog_color * max(fog_extinction - local_fog.w, 0.0)
                + local_fog.rgb
                + rain_color * rain_extinction
                + snow_color * snow_extinction
                + ninja.scattering
                + snowdust.scattering
            ) / extinction;
        }

        let ambient_scale = djk_select(0.28, 1.0, authored_depth > 0.001);
        let ambient_scatter = medium_color * ambient_scale;
        let sun_scatter = medium_color * sun_color * phase * direct_visibility * (0.42 * sun_intensity);
        let local_scatter = local_light_scattering(gid, world, midpoint_depth, ray, medium_color, g);
        let source = ambient_scatter + sun_scatter + local_scatter;
        let integrated_step = source * (1.0 - step_transmittance) + ninja.emission * ninja_fog_emission_integral(extinction, step_transmittance) + snowdust.emission * ninja_snow_dust_emission_integral(extinction, step_transmittance);
        scattering += transmittance * integrated_step;
        transmittance *= step_transmittance;

        let index = slice * FROXEL_X * FROXEL_Y + gid.y * FROXEL_X + gid.x;
        integrated_fog[index] = float4(scattering, transmittance);
        previous_depth = current_depth;
    }
}

float ninja_snow_dust_emission_integral(float tau, float transmittance) { if ((tau < 1.0e-4)) { return 1.0 - 0.5 * tau; } return (1.0 - transmittance) / tau; }
struct NinjaFogSample {
    float extinction;
    float3 albedo;
    float3 emission;
};
NinjaFogSample djk_make_NinjaFogSample(float p_extinction, float3 p_albedo, float3 p_emission) { NinjaFogSample v; v.extinction = p_extinction; v.albedo = p_albedo; v.emission = p_emission; return v; }

struct NinjaFogVolume {
    float4 base_width;
    float4 height_cover_time;
    float4 sky_rgb;
    uint4 preset;
    float4 ground_bounds;
    float4 sim_centre;
};

struct NinjaFogSegment {
    float optical_depth;
    float3 scattering;
    float3 emission;
};
NinjaFogSegment djk_make_NinjaFogSegment(float p_optical_depth, float3 p_scattering, float3 p_emission) { NinjaFogSegment v; v.optical_depth = p_optical_depth; v.scattering = p_scattering; v.emission = p_emission; return v; }

[[vk::binding(0, 1)]] ConstantBuffer<NinjaFogVolume> ninja_fog : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> ninja_fog_vd : register(t1, space1);
[[vk::binding(2, 1)]] Texture2D<float4> ninja_fog_height : register(t2, space1);
[[vk::binding(3, 1)]] Texture3D<float4> ninja_fog_noise1 : register(t3, space1);
[[vk::binding(4, 1)]] Texture3D<float4> ninja_fog_noise2 : register(t4, space1);
[[vk::binding(5, 1)]] SamplerState ninja_fog_clamp : register(s5, space1);
[[vk::binding(6, 1)]] SamplerState ninja_fog_wrap : register(s6, space1);
[[vk::binding(7, 1)]] Texture2D<float4> ninja_fog_ground : register(t7, space1);
[[vk::binding(8, 1)]] Texture2D<float4> ninja_mist_passive_density : register(t8, space1);
[[vk::binding(9, 1)]] Texture2D<float4> ninja_mist_passive_velocity : register(t9, space1);

static const float NINJA_CM_PER_MAP_UNIT = 2.54;

float ninja_fog_emission_integral(float optical_depth, float transmittance) {
    if ((optical_depth < 1.0e-4)) {
        return 1.0 - 0.5 * optical_depth;
    }
    return (1.0 - transmittance) / optical_depth;
}

float2 ninja_fog_ray_bounds(float3 origin, float3 ray) {
    let centre = ninja_fog.base_width.xyz;
    let half_width = 0.5 * ninja_fog.height_cover_time.y;
    let lower = centre + float3(-half_width, ninja_fog.ground_bounds.x, -half_width);
    let upper = centre + float3(half_width, ninja_fog.ground_bounds.y + ninja_fog.height_cover_time.x, half_width);
    return fog_ray_box(origin, ray, lower, upper);
}

float2 ninja_fog_ground_at(float3 world) {
    let base = ninja_fog.base_width.xyz;
    let cover = ninja_fog.height_cover_time.y;
    let uv = (float2(world.x, -world.z) - ninja_fog.ground_bounds.zw) / cover + 0.5;
    if ((any(uv < float2(0.0)) || any(uv > float2(1.0)))) {
        return float2(0.0);
    }

    let size = djk_dimensions(ninja_fog_ground);
    let grid = uv * float2(size);
    let cell = min(uint2(grid), size - 1u);
    let plane = ninja_fog_ground.Load(int3(cell, 0));
    if ((plane.z <= 0.0)) {
        return float2(0.0);
    }
    let offset = (grid - float2(cell) - 0.5) * (cover / float2(size));
    let height = base.y + plane.w - dot(plane.xy, offset) / plane.z;
    return float2(height, 1.0);
}

NinjaFogSample ninja_fog_sample(float3 world, float3 eye, float3 sun_direction, float3 world_ddx, float3 world_ddy) {
    let ground = ninja_fog_ground_at(world);
    let empty = djk_make_NinjaFogSample(0.0, float3(0.0), float3(0.0));
    if ((ground.y == 0.0)) {
        return empty;
    }
    if ((ninja_fog.preset.x == 3u)) {
        return ninja_mist_material(world, ground.x, eye, -sun_direction, world_ddx, world_ddy, false);
    }
    let base = float3(ninja_fog.base_width.x, ground.x, ninja_fog.base_width.z);
    let height = ninja_fog.height_cover_time.x;
    if ((world.y < base.y || world.y > base.y + height)) {
        return empty;
    }
    return ninja_fog_density(
        world * NINJA_CM_PER_MAP_UNIT, eye * NINJA_CM_PER_MAP_UNIT,
        base * NINJA_CM_PER_MAP_UNIT, ninja_fog.base_width.w * NINJA_CM_PER_MAP_UNIT,
        height * NINJA_CM_PER_MAP_UNIT, ninja_fog.height_cover_time.z, ninja_fog.preset.x,
        ninja_fog.sky_rgb.xyz, -sun_direction, true,
        world_ddx * NINJA_CM_PER_MAP_UNIT, world_ddy * NINJA_CM_PER_MAP_UNIT);
}

NinjaFogSegment ninja_fog_segment(float3 ray, float2 bounds, float start, float end, float3 sun_direction, float3 forward, float3 ray_dx, float3 ray_dy) {
    let lo = max(bounds.x, start);
    let hi = min(bounds.y, end);
    if ((lo >= hi)) {
        return djk_make_NinjaFogSegment(0.0, float3(0.0), float3(0.0));
    }
    let eye = settings.camera_pos_time.xyz;
    let ray_t = 0.5 * (hi + lo);
    let djk_point = eye + ray * ray_t;

    let view_depth = ray_t * dot(ray, forward);
    let world_ddx = ray_dx * (view_depth / dot(ray_dx, forward)) - ray * ray_t;
    let world_ddy = ray_dy * (view_depth / dot(ray_dy, forward)) - ray * ray_t;
    let djk_sample = ninja_fog_sample(djk_point, eye, sun_direction, world_ddx, world_ddy);
    
    let metres = (hi - lo) * (NINJA_CM_PER_MAP_UNIT / 100.0);
    let optical_depth = djk_sample.extinction * metres;
    return djk_make_NinjaFogSegment(optical_depth, djk_sample.albedo * optical_depth, djk_sample.emission * metres);
}

struct NinjaFogNoise {
    float3 scale;
    float3 drift;
    float strength;
    float speed;
    float density_weight;
};
NinjaFogNoise djk_make_NinjaFogNoise(float3 p_scale, float3 p_drift, float p_strength, float p_speed, float p_density_weight) { NinjaFogNoise v; v.scale = p_scale; v.drift = p_drift; v.strength = p_strength; v.speed = p_speed; v.density_weight = p_density_weight; return v; }

static const float NINJA_FOG_EMITTER_EXTENTS_CM = 20000.0;

float ninja_fog_sat(float v) {
    return clamp(v, 0.0, 1.0);
}

float ninja_fog_pow(float v, float p) {
    
    if ((v <= 2.980233e-8)) {
        return 0.0;
    }
    return pow(v, p);
}

float ninja_fog_edge(float2 uv) {
    
    let delta = abs(2.0 * uv - float2(1.0));
    return ninja_fog_sat((1.0 - max(delta.x, delta.y)) / 0.2 - 0.01);
}

float ninja_fog_flow_noise(Texture3D<float4> image, float3 world_cm, float3 velocity, float density, float time, NinjaFogNoise tuning, float3 world_ddx, float3 world_ddy) {

    let uvw = world_cm * tuning.scale / NINJA_FOG_EMITTER_EXTENTS_CM + time * tuning.drift;
    let root_scale = sqrt(tuning.scale);
    let phase = frac(time * (0.7 * tuning.speed) * root_scale);
    let phase_next = frac(phase + float3(0.5));
    let weight = lerp(1.0, ninja_fog_sat(density), tuning.density_weight);
    let displacement = -velocity * (0.5 * 0.8 * tuning.strength * weight) * root_scale;

    let duvw_dx = world_ddx * tuning.scale / NINJA_FOG_EMITTER_EXTENTS_CM;
    let duvw_dy = world_ddy * tuning.scale / NINJA_FOG_EMITTER_EXTENTS_CM;
    let a = image.SampleGrad(ninja_fog_wrap, uvw + displacement * (phase - float3(0.5)), duvw_dx, duvw_dy).r;
    let b = image.SampleGrad(ninja_fog_wrap, uvw + displacement * (phase_next - float3(0.5)), duvw_dx, duvw_dy).r;
    
    return lerp(a, b, abs(2.0 * phase.x - 1.0));
}

NinjaFogSample ninja_fog_density(float3 world_cm, float3 eye_cm, float3 base_cm, float width_cm, float height_cm, float time, uint preset, float3 sky_rgb, float3 light_direction, bool extend, float3 world_ddx_cm, float3 world_ddy_cm) {
    let plastic = preset == 1u;
    let scattered = preset == 2u;
    let position = (world_cm - base_cm).xzy * float3(1.0, -1.0, 1.0);
    let world = world_cm.xzy * float3(1.0, -1.0, 1.0);
    let world_ddx = world_ddx_cm.xzy * float3(1.0, -1.0, 1.0);
    let world_ddy = world_ddy_cm.xzy * float3(1.0, -1.0, 1.0);
    
    let uv = position.xy / width_cm + float2(0.505);
    let edge = ninja_fog_edge(uv);
    let passive_density = djk_select(0.625, 0.5, plastic); 
    var density = djk_select(0.0, passive_density, extend);
    var velocity = float3(0.0);
    var vd = float4(0.0);
    if ((edge > 0.0)) {
        vd = ninja_fog_vd.SampleLevel(ninja_fog_clamp, uv, 0.0);
        density = lerp(density, vd.b, edge);
        
        velocity = float3(vd.rg * edge, 0.0);
    }

    let height = ninja_fog_height.SampleLevel(ninja_fog_wrap, world.xy * (0.012 * 0.01), 0.0).r - 0.5;
    let height_with_offset = height + djk_select(0.0, 0.001, plastic);
    let z = position.z * 0.01 + 0.005 - height_with_offset;
    let soften = djk_select(1.4, 1.0, plastic || scattered);
    let density_power = djk_select(djk_select(0.5, 1.0, scattered), 0.4, plastic);
    let density_mult = djk_select(3.0, 1.5, scattered);
    let volume = density_mult * ninja_fog_pow(density, density_power)
        * (1.0 - ninja_fog_sat((abs(z) - 0.1 * density + 0.5 * soften) / soften));

    var noise1 = djk_make_NinjaFogNoise(float3(4.0), float3(0.004, -0.008, 0.0), 0.2, 0.5, 1.0);
    var noise2 = djk_make_NinjaFogNoise(float3(40.0), float3(0.1, -0.1, 0.0), 0.2, 0.25, 0.5);
    var noise1_hardness = 0.9;
    var noise1_offset = 0.0;
    var noise1_fade = 0.0;
    var noise2_power = -1.0;
    var noise2_offset = 0.0;
    var noise2_fade = 0.0;
    if ((plastic)) {
        noise1 = djk_make_NinjaFogNoise(float3(8.0, 8.0, 0.8), float3(0.05, -0.02, -0.02), 0.2, 0.2, -1.0);
        noise1_hardness = 1.3;
        noise1_offset = -1.4;
        noise1_fade = 0.5;
    } else if ((scattered)) {
        noise1 = djk_make_NinjaFogNoise(float3(2.0), float3(0.006, -0.03, 0.0), 0.1, 0.5, 0.1);
        noise2.scale = float3(25.0);
        noise1_hardness = 0.55;
        noise1_offset = -0.3;
        noise1_fade = -0.95;
        noise2_power = -0.35;
        noise2_offset = -0.25;
        noise2_fade = -0.6;
    }
    let n1 = ninja_fog_flow_noise(ninja_fog_noise1, world, velocity, density, time, noise1, world_ddx, world_ddy);
    var raw_noise = lerp(ninja_fog_pow(n1, 10.0 * (1.0 - noise1_hardness)) + noise1_offset, 0.0, noise1_fade);
    if ((!plastic)) {
        let n2 = ninja_fog_flow_noise(ninja_fog_noise2, world, velocity, density, time, noise2, world_ddx, world_ddy);
        raw_noise += lerp(1.0 - (ninja_fog_pow(n2, noise2_power) + noise2_offset), 0.0, noise2_fade);
    }
    var noised = volume - raw_noise;
    let gradient = ninja_fog_sat(1.0 - djk_select(0.5, 1.0, plastic || scattered)
        * ((0.1 + soften) * 0.5 - z) / (0.1 + soften));
    var albedo = float3(1.0, 0.969737, 0.822610);
    var ambient_color = float3(0.411458);
    var fade_offset = djk_select(1.0, 3.0, scattered);
    if ((plastic)) {
        
        let cover_width = djk_select(width_cm, max(width_cm, 20000.0), extend);
        let cover_uv = position.xy / cover_width;
        let xy = clamp(10.0 * (float2(0.5) - abs(cover_uv)), float2(0.0), float2(1.0));
        noised = lerp(-2.0, noised, min(xy.x, xy.y));

        let dx = ninja_fog_vd.SampleLevel(ninja_fog_clamp, uv + float2(0.005, 0.0), 0.0).b - vd.b;
        let dy = ninja_fog_vd.SampleLevel(ninja_fog_clamp, uv + float2(0.0, 0.005), 0.0).b - vd.b;
        let light = light_direction.xzy * float3(1.0, -1.0, 1.0);
        let normal_term = dot(float3(-10.0 * float2(dx, dy) * edge, 1.0), light);
        albedo = float3(0.609375, 0.549160, 0.472054) * ninja_fog_pow(volume, 0.25) * gradient
            + float3(normal_term);
        ambient_color = float3(0.185350, 0.266661, 0.300000);
        fade_offset = 2.0;
    } else {
        noised *= 1.0 - ninja_fog_sat((distance(world_cm, eye_cm) - 5000.0) / 10000.0);
    }

    let inside_height = position.z >= 0.0 && position.z <= height_cm;
    let support = djk_select(edge, 1.0, extend);
    let fade = djk_select(0.0, ninja_fog_sat(fade_offset - z) * support, inside_height);
    let grey_sky = dot(sky_rgb, float3(1.0 / 3.0));
    let emission = 2.0 * ambient_color * noised * gradient * lerp(float3(grey_sky), sky_rgb, 0.5) * fade;
    return djk_make_NinjaFogSample(
        clamp(noised * fade, 0.0, 65000.0),
        clamp(albedo, float3(0.0), float3(1.0)),
        clamp(emission, float3(0.0), float3(65000.0))
    );
}

float ninja_mist_flow(float3 coord, float3 dx, float3 dy, float3 scale, float2 velocity, float strength, float speed, float time) {
    let root = sqrt(scale);
    let phase = frac(time * (speed * 0.7) * root);
    let next = frac(phase + float3(0.5));
    let displacement = -float3(velocity, 0.0) * root * (0.5 * 0.8 * strength);
    let a = ninja_fog_noise1.SampleGrad(ninja_fog_wrap, coord + displacement * (phase - 0.5), dx, dy).r;
    let b = ninja_fog_noise1.SampleGrad(ninja_fog_wrap, coord + displacement * (next - 0.5), dx, dy).r;
    return lerp(a, b, abs(phase.x * 2.0 - 1.0));
}

NinjaFogSample ninja_mist_sample(float extinction, float3 albedo, float3 emission) {
    return djk_make_NinjaFogSample(clamp(extinction, 0.0, 65000.0),
        clamp(albedo, float3(0.0), float3(1.0)),
        clamp(emission, float3(0.0), float3(65000.0)));
}

NinjaFogSample ninja_mist_material(float3 world, float ground, float3 eye, float3 sun, float3 ddx, float3 ddy, bool hvol) {
    let axes = float3(1.0, -1.0, 1.0) * NINJA_CM_PER_MAP_UNIT;
    let p = mul(world.xzy, axes);
    let dx = mul(ddx.xzy, axes);
    let dy = mul(ddy.xzy, axes);
    let local = mul((world - ninja_fog.sim_centre.xyz).xzy, axes);
    let height = (world.y - ground) * NINJA_CM_PER_MAP_UNIT;
    let time = ninja_fog.height_cover_time.z;
    let sky = ninja_fog.sky_rgb.xyz;
    let grey = float3((sky.r + sky.g + sky.b) / 3.0);

    if ((hvol)) {
        let extent = float3(3200.0, 3200.0, 1500.0);
        let uvw = local / extent + 0.5;
        let xy = clamp(10.0 * (float2(0.5) - abs(uvw.xy - 0.5)), float2(0.0), float2(1.0));
        let edge = min(xy.x, xy.y) * clamp(2.0 * (1.0 - uvw.z) * (1.0 - uvw.z), 0.0, 1.0);
        let vd = ninja_fog_vd.SampleLevel(ninja_fog_clamp, uvw.xy, 0.0);
        let z = height / extent.z - 0.01;
        let ratio = extent.z / extent.x;
        let soften = 0.02 / ratio;
        let extrusion = clamp((abs(z) - (0.05 / ratio) * vd.b) / soften + 0.5, 0.0, 1.0);
        let volume = 0.65 * vd.b * (1.0 - extrusion);
        if ((volume <= 0.0 || edge <= 0.0)) {
            return ninja_mist_sample(0.0, float3(0.8), float3(0.0));
        }
        let scale = float3(7.0, 7.0, 7.0 * ratio);
        let multiplier = scale / extent;
        let noise = ninja_mist_flow(p * multiplier + float3(-0.05 * time, 0.0, 0.0),
            dx * multiplier, dy * multiplier, scale, vd.rg,
            0.4 * lerp(1.0, clamp(vd.b, 0.0, 1.0), 0.5), 0.6, time);
        let raw_noise = 0.5 * ninja_fog_pow(noise, 15.0);
        let density = (volume - raw_noise) * edge;
        let ao = ninja_fog_pow(ninja_fog_pow(density, 0.75)
            * (1.0 - ninja_fog_pow(density, 1.4)), 0.95) - 0.5 * min(0.05, raw_noise);
        let ambient = float3(0.3, 0.238416, 0.223390);
        let gradient = clamp(1.0 - 0.5 * (0.085 - z) / 0.17, 0.0, 1.0);
        let emissive = ambient * lerp(2.0 * density, ao, 0.25) * gradient * lerp(grey, sky, 0.4);
        return ninja_mist_sample(density, float3(0.8), emissive);
    }

    let extent = 20000.0;
    let uv = p.xy * (3.0 / extent) + time * float2(0.015, -0.01);
    let du = dx.xy * (3.0 / extent);
    let dv = dy.xy * (3.0 / extent);
    let d = ninja_mist_passive_density.SampleGrad(ninja_fog_wrap, uv, du, dv).r;
    let vx = ninja_mist_passive_velocity.SampleGrad(ninja_fog_wrap, uv, du, dv).rg;
    let z = height / extent - 0.001;
    let volume = ninja_fog_pow(d, 0.4) * 16.0
        * (1.0 - clamp((abs(z) - 0.2 * d) / 0.01 + 0.5, 0.0, 1.0));
    let scale = float3(8.0, 8.0, 0.8);
    let multiplier = scale / extent;
    let noise = ninja_mist_flow(p * multiplier + time * float3(0.15, 0.0, -0.02),
        dx * multiplier, dy * multiplier, scale, vx,
        0.2 * lerp(1.0, clamp(d, 0.0, 1.0), -1.0), 0.2, time);
    let raw_noise = 0.6 * (ninja_fog_pow(noise, -4.0) - 1.4);
    let xy = clamp(10.0 * (float2(0.5) - abs(local.xy / extent)), float2(0.0), float2(1.0));
    let distance_cm = distance(world, eye) * NINJA_CM_PER_MAP_UNIT;
    let camera_fade = clamp((distance_cm - 1000.0) / 1500.0, 0.0, 1.0);
    let density = lerp(-2.0, volume - raw_noise, min(xy.x, xy.y)) * camera_fade;
    let gradient = clamp(1.0 - (0.105 - z) / 0.21, 0.0, 1.0);
    let sx = ninja_mist_passive_density.SampleGrad(ninja_fog_wrap, uv + float2(0.005, 0.0), du, dv).r;
    let sy = ninja_mist_passive_density.SampleGrad(ninja_fog_wrap, uv + float2(0.0, 0.005), du, dv).r;
    let normal = float3(10.0 * float2(d - sx, d - sy), 1.0);
    let light = sun.xzy * float3(1.0, -1.0, 1.0);
    let albedo = float3(0.609375, 0.549160, 0.472054) * ninja_fog_pow(volume, 0.25) * gradient
        + float3(dot(normal, light));
    let emissive = 2.0 * float3(0.185350, 0.266661, 0.300000) * density * gradient * lerp(grey, sky, 0.5);
    return ninja_mist_sample(density, albedo, emissive);
}

struct NinjaSnowDustUniform {
    float4 centre_extent;
    float4 height_origin;
    float4 time_sky;
};

struct NinjaSnowDustSegment {
    float optical_depth;
    float3 scattering;
    float3 emission;
};
NinjaSnowDustSegment djk_make_NinjaSnowDustSegment(float p_optical_depth, float3 p_scattering, float3 p_emission) { NinjaSnowDustSegment v; v.optical_depth = p_optical_depth; v.scattering = p_scattering; v.emission = p_emission; return v; }

[[vk::binding(0, 2)]] ConstantBuffer<NinjaSnowDustUniform> ninja_snow_drift : register(b0, space2);
[[vk::binding(1, 2)]] Texture2D<float4> ninja_snow_drift_source : register(t1, space2);
[[vk::binding(2, 2)]] Texture2D<float4> ninja_snow_drift_height : register(t2, space2);
[[vk::binding(3, 2)]] Texture3D<float4> ninja_snow_drift_volume_noise : register(t3, space2);
[[vk::binding(4, 2)]] SamplerState ninja_snow_drift_repeat : register(s4, space2);
uint djk_count_dynamic_lights() { uint n,stride; dynamic_lights.GetDimensions(n,stride); return n; }

float2 ninja_snow_dust_height_at(float3 djk_point) {
    let uv = (djk_point.xz - ninja_snow_drift.height_origin.xy) / ninja_snow_drift.height_origin.z;
    if ((any(uv < float2(0.0)) || any(uv >= float2(1.0)))) {
        return float2(0.0, 0.0);
    }
    let size = djk_dimensions(ninja_snow_drift_height);
    let pos = clamp(int2(uv * float2(size)), int2(0), int2(size) - int2(1));
    let h = ninja_snow_drift_height.Load(int3(pos, 0));
    return float2(h.x, h.w);
}
NinjaSnowDustSegment ninja_snow_dust_segment(float3 ray, float left, float right) {
    let world = settings.camera_pos_time.xyz + ray * (0.5 * (left + right));
    let ground = ninja_snow_dust_height_at(world);
    if ((ground.y < 0.5)) {
        return djk_make_NinjaSnowDustSegment(0.0, float3(0.0), float3(0.0));
    }
    let s = ninja_snow_dust_density(
        world, ground.x, ninja_snow_drift.centre_extent.xy,
        ninja_snow_drift.centre_extent.z, ninja_snow_drift.time_sky.x,
        ninja_snow_drift.time_sky.yzw);
    let length_metres = (right - left) * (2.54 / 100.0);
    let tau = max(s.extinction, 0.0) * length_metres;
    return djk_make_NinjaSnowDustSegment(tau, s.albedo * tau, s.emission * length_metres);
}

struct NinjaSnowDustSample {
    float extinction;
    float3 albedo;
    float3 emission;
};
NinjaSnowDustSample djk_make_NinjaSnowDustSample(float p_extinction, float3 p_albedo, float3 p_emission) { NinjaSnowDustSample v; v.extinction = p_extinction; v.albedo = p_albedo; v.emission = p_emission; return v; }

NinjaSnowDustSample ninja_snow_dust_density(float3 world, float ground_y, float2 center, float extent, float game_time, float3 sky_rgb) {

    let uv = (world.xz - center) / extent + float2(0.5);
    let density_uv = uv * float2(5.0) + float2(0.0, game_time * 0.6);
    let density2d = ninja_snow_drift_source.SampleLevel(ninja_snow_drift_repeat, density_uv, 0.0).r;
    let height = (world.y - ground_y) / extent;

    let vertical = 1.0 - clamp((height - 0.03 + 0.5 * 0.02) / 0.02, 0.0, 1.0);
    let density3d = 15.0 * pow(max(density2d, 0.0), 0.25) * max(vertical, 0.0);

    let noise_uv = float3(uv, height) * 5.0 + float3(0.0, game_time * 0.1, game_time * 0.02);
    let noise = ninja_snow_drift_volume_noise.SampleLevel(ninja_snow_drift_repeat, noise_uv, 0.0).r;

    let raw_noise = pow(max(noise, 0.000001), 10.0 * (1.0 - 1.6));
    let noised = density3d - raw_noise;

    let plane = height - (0.5 + 0.001);
    let fade = clamp((plane + 0.0) / -0.5, 0.0, 1.0);
    let optical = max(noised, 0.0) * fade;
    
    let albedo = max(float3(0.0), pow(max(density3d, 0.0), 0.1)
        * float3(5.652427, 8.652094, 10.543000));
    let sky = lerp(float3(dot(sky_rgb, float3(1.0 / 3.0))), sky_rgb, 0.25);
    let emission = float3(0.140554, 0.216057, 0.301961) * sky * optical;
    return djk_make_NinjaSnowDustSample(optical, albedo, emission);
}
