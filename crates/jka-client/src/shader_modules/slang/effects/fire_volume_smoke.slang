// WP06: runtime-composed source candidate: fire_volume_smoke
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

        let extinction = fog_extinction + rain_extinction + snow_extinction  ;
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

            ) / extinction;
        }

        let ambient_scale = djk_select(0.28, 1.0, authored_depth > 0.001);
        let ambient_scatter = medium_color * ambient_scale;
        let sun_scatter = medium_color * sun_color * phase * direct_visibility * (0.42 * sun_intensity);
        let local_scatter = local_light_scattering(gid, world, midpoint_depth, ray, medium_color, g);
        let source = ambient_scatter + sun_scatter + local_scatter;
        let integrated_step = source * (1.0 - step_transmittance)  ;
        scattering += transmittance * integrated_step;
        transmittance *= step_transmittance;

        let index = slice * FROXEL_X * FROXEL_Y + gid.y * FROXEL_X + gid.x;
        integrated_fog[index] = float4(scattering, transmittance);
        previous_depth = current_depth;
    }
}

struct NinjaVolumeParams {
    column_major float4x4 unjittered_inv_view_proj;
    column_major float4x4 prev_view_proj;
    column_major float4x4 view_proj;
    float4 jitter[4];
    uint4 grid;
    float4 grid_z;
    float4 view;
    float4 misc;
    uint4 frame;
};

static const float NINJA_VOLUME_GRID_PIXEL_SIZE = 5.0;

float3 nv_world_ray(float2 uv) {
    
    let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var far = mul(nv.unjittered_inv_view_proj, ndc);
    far = far / max(abs(far.w), 1.0e-6);
    return normalize(far.xyz - nv.view.xyz);
}

float3 nv_forward() {
    return nv_world_ray(float2(0.5, 0.5));
}

float nv_depth_from_zslice(float zslice) {
    return (exp2(zslice / nv.grid_z.z) - nv.grid_z.y) / nv.grid_z.x;
}

float nv_normalized_zslice(float scene_depth) {
    return log2(scene_depth * nv.grid_z.x + nv.grid_z.y) * nv.grid_z.z / float(nv.grid.z);
}

float3 nv_cell_world(float3 grid_coordinate, float3 cell_offset) {
    let volume_uv = (grid_coordinate.xy + cell_offset.xy) / float2(nv.grid.xy);
    let scene_depth = nv_depth_from_zslice(max(grid_coordinate.z + cell_offset.z, 0.0));
    let ray = nv_world_ray(volume_uv);
    return nv.view.xyz + ray * (scene_depth / dot(ray, nv_forward()));
}

struct NinjaFlameVolumeSample {
    float3 extinction;
    float3 emission;
    float3 albedo;
};
NinjaFlameVolumeSample djk_make_NinjaFlameVolumeSample(float3 p_extinction, float3 p_emission, float3 p_albedo) { NinjaFlameVolumeSample v; v.extinction = p_extinction; v.emission = p_emission; v.albedo = p_albedo; return v; }

struct FlameSmokeVolume {
    float4 centre_time;
    float4 axis_x;
    float4 axis_y;
    float4 axis_z;
    float4 resolution;
    float4 sky_rgb;
    float4 baked_ambient;
    float4 plume_flow;
};

[[vk::binding(0, 1)]] ConstantBuffer<FlameSmokeVolume> flame_smoke : register(b0, space1);
[[vk::binding(1, 1)]] Texture2D<float4> flame_velocity_density : register(t1, space1);
[[vk::binding(2, 1)]] Texture3D<float4> flame_volume_noise : register(t2, space1);
[[vk::binding(3, 1)]] SamplerState flame_clamp : register(s3, space1);
[[vk::binding(4, 1)]] SamplerState flame_wrap : register(s4, space1);

float3 hv_box_centre() { return flame_smoke.centre_time.xyz; }
float3x3 hv_box_axes() {
    return transpose(float3x3(flame_smoke.axis_x.xyz, flame_smoke.axis_y.xyz, flame_smoke.axis_z.xyz));
}
float3 hv_box_half_extent() {
    return float3(flame_smoke.axis_x.w, flame_smoke.axis_y.w, flame_smoke.axis_z.w);
}
float3 hv_box_resolution() { return flame_smoke.resolution.xyz; }

float hv_max_steps() { return 196.0; }
float hv_max_distance() { return 30000.0 / HV_CM_PER_MAP_UNIT; }
bool hv_support(float3 world, float pad) { return true; }

float2 rising_smoke_uv(float2 uv) {
    let flow = flame_smoke.plume_flow;
    let away_from_root = smoothstep(0.02, 0.14, flow.y - uv.y);
    if ((away_from_root == 0.0)) { return uv; }
    let aspect = flame_smoke.axis_y.w / flame_smoke.axis_x.w;
    let world_aspect = float2(1.0, aspect);
    var warped = uv;
    for (var i = 0; i < 2; i += 1) {
        let age = frac(flow.w) + float(i);
        let side = djk_select(-1.0, 1.0, ((int(floor(flow.w)) - i) & 1) == 0);
        let centre = flow.xy + float2(side * (0.10 + 0.05 * age), -flow.z * age);
        let radius = 0.19 + 0.08 * age;
        let offset = (warped - centre) * world_aspect;
        let radial = dot(offset, offset) / (radius * radius);
        if ((radial < 1.0)) {
            let strength = smoothstep(0.1, 0.65, age) * (1.0 - smoothstep(1.25, 2.0, age));
            let angle = -side * 5.0 * strength * away_from_root * (1.0 - radial) * (1.0 - radial);
            let s = sin(angle);
            let c = cos(angle);
            let rolled = float2(c * offset.x - s * offset.y, s * offset.x + c * offset.y);
            warped = centre + rolled / world_aspect;
        }
    }
    return warped;
}

HvSample hv_sample(float3 world, float3 eye, float3 ray_dx, float3 ray_dy) {
    let uvw = 0.5 * hv_to_local(world) / hv_box_half_extent() + 0.5;
    var weight = 1.0;
    var smoke_uv = uvw;
    if ((flame_smoke.resolution.w > 0.0)) {

        let centred = 2.0 * uvw - float3(1.0);
        let envelope = 1.0 - dot(centred, centred);
        if ((envelope <= 0.0)) {
            return djk_make_HvSample(float3(0.0), float3(0.0), float3(0.0));
        }
        weight = envelope * envelope * flame_smoke.resolution.w;
        smoke_uv = float3(rising_smoke_uv(uvw.xy), uvw.z);
    }
    let s = ninja_flame_volume(smoke_uv, flame_smoke.centre_time.w, flame_smoke.sky_rgb.rgb);
    let extinction = s.extinction * weight;
    let baked_scatter = extinction * s.albedo * flame_smoke.baked_ambient.rgb;
    return djk_make_HvSample(extinction, s.emission * weight + baked_scatter, s.albedo);
}

static const float smoke_z_aspect = 250.0 / 800.0;

float3 smoke_blackbody(float temp) {
    let u = (0.860117757 + 1.54118254e-4 * temp + 1.28641212e-7 * temp * temp)
        / (1.0 + 8.42420235e-4 * temp + 7.08145163e-7 * temp * temp);
    let v = (0.317398726 + 4.22806245e-5 * temp + 4.20481691e-8 * temp * temp)
        / (1.0 - 2.89741816e-5 * temp + 1.61456053e-7 * temp * temp);
    let x = 3.0 * u / (2.0 * u - 8.0 * v + 4.0);
    let y = 2.0 * v / (2.0 * u - 8.0 * v + 4.0);
    let z = 1.0 - x - y;
    let xyz = float3(x / y, 1.0, z / y);
    let rgb = transpose(float3x3(float3(3.2404542, -0.9692660, 0.0556434), float3(-1.5371385, 1.8760108, -0.2040259), float3(-0.4985314, 0.0415560, 1.0572252))) * xyz;
    return max(rgb, float3(0.0)) * pow(0.0004 * temp, 4.0);
}

float3 smoke_noise1(float3 uvw, float2 velocity, float density, float time) {

    let noise_uvw = float3(uvw.xy, uvw.z * smoke_z_aspect) + float3(0.0, 0.0, 0.05 * time);

    let mask = lerp(1.0, clamp(density, 0.0, 1.0), -0.5);
    let offset = -0.16 * mask * velocity;
    let cycle = time * 0.35;
    let phase0 = frac(cycle) - 0.5;
    let phase1 = frac(cycle + 0.5) - 0.5;
    let a = flame_volume_noise.SampleLevel(flame_wrap, noise_uvw + float3(0.5 + 0.5 * offset * phase0, 0.0), 0.0).rgb;
    let b = flame_volume_noise.SampleLevel(flame_wrap, noise_uvw + float3(0.5 + 0.5 * offset * phase1, 0.0), 0.0).rgb;
    return lerp(a, b, abs(2.0 * phase0));
}

NinjaFlameVolumeSample ninja_flame_volume(float3 uvw, float time, float3 sky_rgb) {
    let vd = flame_velocity_density.SampleLevel(flame_clamp, uvw.xy, 0.0);
    let density = max(vd.b, 0.0);

    let slab = 1.0 - clamp((abs(uvw.z - 0.35) - density * 0.3 + 0.15) / 0.3, 0.0, 1.0);
    let body = pow(density, 0.4) * 0.5 * slab;

    let noise = pow(max(smoke_noise1(uvw, vd.rg, density, time), float3(0.0)), float3(20.0));
    
    let edge_uv = clamp((float2(0.5) - abs(uvw.xy - float2(0.5))) * 4.0, float2(0.0), float2(1.0));
    let edge = min(edge_uv.x, edge_uv.y);
    let extinction = edge * (float3(body) - noise); 

    let sphere = clamp((1.0 - distance(uvw, float3(0.5, 0.52, 0.5)) / 0.05) / 17.0, 0.0, 1.0);
    let sphere_emission = float3(8000.0, 400.0, 6.0) * sphere * sphere * extinction;
    
    let blackbody = smoke_blackbody(pow(max(extinction.x, 0.0), 1.2) * 5000.0);

    let e = max(extinction, float3(0.0));
    let occlusion = pow(e, float3(0.75)) * (float3(1.0) - pow(e, float3(1.4)))
        - 0.4 * min(float3(0.04), noise);
    let gradient = clamp(0.35 + uvw.z, 0.0, 1.0);
    let sky = lerp(float3((sky_rgb.r + sky_rgb.g + sky_rgb.b) / 3.0), sky_rgb, 0.5);
    let ambient = float3(0.3) * occlusion * gradient * sky;
    let emission = sphere_emission + blackbody + ambient;
    return djk_make_NinjaFlameVolumeSample(
        clamp(extinction, float3(0.0), float3(65000.0)),
        clamp(emission, float3(0.0), float3(65000.0)),
        float3(0.260417));
}

struct HvSample {
    float3 extinction;
    float3 emission;
    float3 albedo;
};
HvSample djk_make_HvSample(float3 p_extinction, float3 p_emission, float3 p_albedo) { HvSample v; v.extinction = p_extinction; v.emission = p_emission; v.albedo = p_albedo; return v; }

[[vk::binding(0, 2)]] ConstantBuffer<NinjaVolumeParams> nv : register(b0, space2);
[[vk::binding(1, 2)]] Texture2D<float4> hv_depth : register(t1, space2);
[[vk::binding(2, 2)]] Texture2D<float4> hv_blue_noise : register(t2, space2);
[[vk::image_format("rgba16f")]] [[vk::binding(3, 2)]] RWTexture3D<float4> hv_cache_write : register(u3, space2);
[[vk::binding(4, 2)]] Texture3D<float4> hv_cache : register(t4, space2);
[[vk::image_format("rgba16f")]] [[vk::binding(5, 2)]] RWTexture2D<float4> hv_radiance : register(u5, space2);
[[vk::binding(6, 2)]] SamplerState hv_cache_sampler : register(s6, space2);

[[vk::binding(7, 2)]] Texture2D<float4> hv_history : register(t7, space2);
uint djk_count_dynamic_lights() { uint n,stride; dynamic_lights.GetDimensions(n,stride); return n; }

static const float HV_HISTORY_WEIGHT = 0.9;
groupshared float4 hv_tile[64];

static const float HV_ISOTROPIC_PHASE = 1.0 / (4.0 * 3.141592653589793);
static const float HV_CM_PER_MAP_UNIT = 2.54;

float3 hv_to_local(float3 world) {
    return mul((world - hv_box_centre()), hv_box_axes());
}

float3 hv_from_uvw(float3 uvw) {
    return hv_box_centre() + mul(hv_box_axes(), ((2.0 * uvw - 1.0) * hv_box_half_extent()));
}

float3 hv_local_light_scattering(uint3 froxel, float3 world, float depth, float3 ray) {

    let flags = lighting_settings.feature_flags;
    if ((lighting_settings.values.x == 0u || lighting_settings.values.y == 0u
        || (flags.x == 0u && (flags.z & 0xffu) == 0u && (flags.z & 0x1000u) == 0u))) {
        return float3(0.0);
    }
    let cluster = cluster_for_froxel(froxel, depth);
    var result = float3(0.0);
    for (var i = 0u; i < min(cluster.count, 32u); i++) {
        let index = cluster.indices[i];
        if ((index >= lighting_settings.values.y || index >= djk_count_dynamic_lights())) {
            continue;
        }
        let light = dynamic_lights[index];
        if ((light.shape.w < -0.5 || light.shadow.y > 0.5)) {
            continue;
        }
        var source = light.position_radius.xyz;
        
        if ((light.emitter.w < -0.5 && light.shadow.w >= 0.5)) {
            let half = light.emitter.xyz;
            let projection = clamp(dot(world - source, half) / max(dot(half, half), 1.0e-6), -1.0, 1.0);
            source += projection * half;
        }
        let to_light = source - world;
        let distance_to_light = length(to_light);
        if ((distance_to_light <= 0.001 || distance_to_light >= max(light.position_radius.w, 1.0))) {
            continue;
        }
        let toward_light = to_light / distance_to_light;

        let fx_mode = (flags.z & 0x2000u) != 0u;
        let scaled_fx_intensity = light.color_intensity.a * djk_select(
            1.0, 1.0 / 2.43, fx_mode && light.shadow.y > -0.001
        );
        let intensity = djk_select(
            clamp(light.color_intensity.a / 300.0, 0.0, 4.0),
            clamp(scaled_fx_intensity, 0.0, 4.0),
            light.shadow.w >= 0.5
        );
        result += light.color_intensity.rgb * intensity
            * local_light_attenuation(light, distance_to_light)
            * emitter_visibility(light, toward_light)
            * local_shadow_visibility(light, world)
            * phase_henyey_greenstein(dot(ray, toward_light), 0.0)
            * 0.16;
    }
    return result;
}

[shader("compute")]
[numthreads(4,4,4)]
void hv_build_lighting_cache(uint3 gid : SV_DispatchThreadID) {
    let size = djk_dimensions(hv_cache_write);
    if ((any(gid >= size))) {
        return;
    }
    let uvw = (float3(gid) + 0.5) / float3(size);
    let world = hv_from_uvw(uvw);
    var light = float3(0.0);
    
    let pad = 2.0 * hv_box_half_extent().y / float(size.y);
    if ((hv_support(world, pad))) {
        let to_point = world - nv.view.xyz;
        let radial = length(to_point);
        let ray = to_point / max(radial, 1.0e-4);
        if ((settings.sun_direction_enabled.w > 0.5)) {
            let intensity = clamp(settings.sun_color_intensity.w / 250.0, 0.0, 2.0);
            light += settings.sun_color_intensity.rgb * shadow_visibility(world, radial) * (0.42 * intensity);
        }
        
        let clip = mul(nv.view_proj, float4(world, 1.0));
        if ((clip.w > 0.0)) {
            let screen = clamp(clip.xy / clip.w * float2(0.5, -0.5) + 0.5,
                float2(0.0), float2(0.99999));
            let cell = uint2(screen * float2(float(FROXEL_X), float(FROXEL_Y)));
            light += hv_local_light_scattering(uint3(cell, 0u), world, radial, ray)
                / HV_ISOTROPIC_PHASE;
        }
    }
    hv_cache_write[gid] = float4(light, 0.0);
}

[shader("compute")]
[numthreads(8,8,1)]
void hv_render(uint3 gid : SV_DispatchThreadID, uint3 lid : SV_GroupThreadID) {
    let size = djk_dimensions(hv_radiance);
    
    let inside = all(gid.xy < size);
    let pixel = min(gid.xy, size - 1u) * nv.frame.y;
    let uv = (float2(pixel) + 0.5) / nv.misc.xy;
    let depth_size = djk_dimensions(hv_depth);
    let depth_pixel = min(uint2(uv * float2(depth_size)), depth_size - 1u);
    let ray = nv_world_ray(uv);
    let eye = nv.view.xyz;
    let radial = hv_depth.Load(int3(depth_pixel, 0)).x;
    let limit = min(radial, hv_max_distance() / dot(ray, nv_forward()));
    
    let half = hv_box_half_extent();
    let bounds = fog_ray_box(hv_to_local(eye), mul(ray, hv_box_axes()), -half, half);
    let entry = max(bounds.x, 0.0);
    let end = min(bounds.y, limit);
    var radiance = float3(0.0);
    var transmittance = float3(1.0);

    var depth_sum = 0.0;
    var depth_weight = 0.0;
    if ((inside && end > entry)) {
        
        let local_ray = mul(ray, hv_box_axes());
        let candidates = half / (hv_box_resolution() * max(abs(local_ray), float3(1.0e-8)));
        var step = max(min(candidates.x, min(candidates.y, candidates.z)), 0.01 / HV_CM_PER_MAP_UNIT);
        let diagonal = length(2.0 * half);
        if ((uint(diagonal / step) > uint(hv_max_steps()))) {
            step = diagonal / hv_max_steps();
        }
        
        step *= float(max(nv.frame.w, 1u));
        let span = end - entry;
        let count = max(uint(ceil(span / step)), 1u);
        let blue_coord = uint2(pixel.x & 127u, (nv.frame.x & 7u) * 128u + (pixel.y & 127u));
        let jitter = hv_blue_noise.Load(int3(blue_coord, 0)).r;
        let ray_dx = nv_world_ray(uv + float2(1.0 / nv.misc.x, 0.0)) - ray;
        let ray_dy = nv_world_ray(uv + float2(0.0, 1.0 / nv.misc.y)) - ray;
        for (var i = 0u; i < count; i++) {
            let hit = entry + step * (jitter + float(i));
            let world = eye + ray * hit;
            if ((!hv_support(world, 0.0))) {
                continue;
            }
            let djk_sample = hv_sample(world, eye, ray_dx * hit, ray_dy * hit);
            let local_uv = 0.5 * hv_to_local(world) / half + 0.5;
            let light = hv_cache.SampleLevel(hv_cache_sampler, local_uv, 0.0).rgb;
            
            let step_cm = djk_select(step, span - step * float(i), i == count - 1u) * HV_CM_PER_MAP_UNIT;
            radiance += (djk_sample.emission + light * djk_sample.albedo * djk_sample.extinction * HV_ISOTROPIC_PHASE)
                * (step_cm * transmittance);
            let absorbed = dot(transmittance * (float3(1.0) - exp(-djk_sample.extinction * step_cm)),
                float3(0.212639, 0.715169, 0.0721923));
            depth_sum += hit * absorbed;
            depth_weight += absorbed;
            transmittance *= exp(-djk_sample.extinction * step_cm);
            if ((all(transmittance < float3(1.0e-7)))) {
                transmittance = float3(0.0);
                break;
            }
        }
    }
    
    let luminance = dot(transmittance, float3(0.212639, 0.715169, 0.0721923));
    var result = float4(radiance, luminance);

    if (((nv.frame.z & 1u) != 0u)) {
        let local = lid.y * 8u + lid.x;
        hv_tile[local] = result;
        GroupMemoryBarrierWithGroupSync();
        if ((inside && (nv.frame.z & 2u) != 0u)) {
            
            var low = result;
            var high = result;
            for (var dy = -1; dy <= 1; dy++) {
                for (var dx = -1; dx <= 1; dx++) {
                    let x = clamp(int(lid.x) + dx, 0, 7);
                    let y = clamp(int(lid.y) + dy, 0, 7);
                    
                    if ((any(uint2(gid.xy) - lid.xy + uint2(uint(x), uint(y)) >= size))) {
                        continue;
                    }
                    let neighbour = hv_tile[uint(y) * 8u + uint(x)];
                    low = min(low, neighbour);
                    high = max(high, neighbour);
                }
            }
            let history_distance = djk_select(min(limit, end), depth_sum / depth_weight, depth_weight > 1.0e-4);
            let previous = mul(nv.prev_view_proj, float4(eye + ray * max(history_distance, 0.0), 1.0));
            if ((previous.w > 0.0)) {
                let previous_uv = previous.xy / previous.w * float2(0.5, -0.5) + 0.5;
                if ((all(previous_uv >= float2(0.0)) && all(previous_uv <= float2(1.0)))) {
                    let history = hv_history.SampleLevel(hv_cache_sampler, previous_uv, 0.0);
                    result = lerp(result, clamp(history, low, high), HV_HISTORY_WEIGHT);
                }
            }
        }
    }
    if ((inside)) {
        hv_radiance[gid.xy] = result;
    }
}
