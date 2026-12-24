// froxel_fog. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct LocalFogVolume {
    float4 mins;
    float4 maxs;
    float4 color_depth;
};

struct FroxelSettings {
    float4x4 inv_view_proj;
    float4 camera_pos_time;
    float4 sun_direction_enabled;
    float4 sun_color_intensity;
    float4 fog_params;
    float4 fog_color_anisotropy;
    float4 rain_params;
    float4 rain_occlusion;
    float4 rain_wind;
    float4x4 shadow_view_proj[4];
    float4 split_depths;
    float4 shadow_params;
    uint4 grid;
    uint4 local_fog_count;
    LocalFogVolume local_fogs[16];
    float4 sky_min;
    float4 sky_inv_size;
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
    uint indices[64];
};

struct LightingSettings {
    uint4 values;
    uint4 local_shadows;
    uint4 feature_flags;
    float4 map_ambient;
    float4 map_minlight;
};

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

static const float PRECIPITATION_HAZE_HEIGHT = 1200.0;

[[vk::binding(0, 0)]] ConstantBuffer<FroxelSettings> settings : register(b0, space0);

[[vk::binding(1, 0)]] RWStructuredBuffer<float4> integrated_fog : register(u1, space0);

uint djk_length_integrated_fog() { uint n, stride; integrated_fog.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] Texture2DArray<float> shadow_texture : register(t2, space0);

[[vk::binding(3, 0)]] StructuredBuffer<PointLight> dynamic_lights : register(t3, space0);

uint djk_length_dynamic_lights() { uint n, stride; dynamic_lights.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] StructuredBuffer<ClusterRecord> light_clusters : register(t4, space0);

uint djk_length_light_clusters() { uint n, stride; light_clusters.GetDimensions(n,stride); return n; }

[[vk::binding(5, 0)]] ConstantBuffer<LightingSettings> lighting_settings : register(b5, space0);

[[vk::binding(6, 0)]] TextureCubeArray<float> local_shadow_texture : register(t6, space0);

[[vk::binding(7, 0)]] SamplerComparisonState local_shadow_sampler : register(s7, space0);

[[vk::binding(8, 0)]] Texture2D<float4> rain_occlusion_height : register(t8, space0);

[[vk::binding(9, 0)]] Texture2D<float4> wind_noise : register(t9, space0);

[[vk::binding(10, 0)]] SamplerState wind_noise_sampler : register(s10, space0);

[[vk::binding(11, 0)]] Texture2DArray<float> sky_admission_texture : register(t11, space0);

[[vk::binding(12, 0)]] Texture3D<float4> open_sky : register(t12, space0);

[[vk::binding(13, 0)]] SamplerState open_sky_sampler : register(s13, space0);

float3 world_ray(float2 uv);

float slice_edge(uint slice_plus_one);

float phase_henyey_greenstein(float cos_theta, float g);

float shadow_visibility(float3 world, float camera_depth);

ClusterRecord cluster_for_froxel(uint3 gid, float camera_depth);

float local_shadow_visibility(PointLight light, float3 world);

float local_light_attenuation(PointLight light, float distance_to_light);

float emitter_visibility(PointLight light, float3 direction_to_light);

float precipitation_exposure(float3 world);

float weather_air_exposure(float3 world);

float2 weather_wind_offset_jka(float time);

float rain_gust_strength(float3 world);

float open_air(float3 ray, float near, float far);

float fog_wind_density(float3 world);

float2 fog_ray_box(float3 origin, float3 ray, float3 mins, float3 maxs);

float4 local_fog_segment(float3 ray, float near, float far);

float rain_segment_extinction(float3 world, float midpoint_depth, float segment_length, float remaining_optical_depth);

float rain_max_optical_depth();

float snow_segment_extinction(float3 world, float midpoint_depth, float segment_length, float remaining_optical_depth);

float snow_max_optical_depth();

float3 local_light_scattering(uint3 gid, float3 world, float camera_depth, float3 view_ray, float3 fog_color, float g);


float3 world_ray(float2 uv) {
let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var world_far = mul(ndc, settings.inv_view_proj);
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
    let clip = mul(float4(world, 1.0), settings.shadow_view_proj[cascade]);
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
    var stored_depth = textureLoad(shadow_texture, pixel, int(cascade), 0);
    if (settings.shadow_params.w > 0.5 && textureNumLayers(shadow_texture) >= 9u) { stored_depth = max(stored_depth,textureLoad(shadow_texture,pixel,int(cascade)+5,0)); }
    if ((settings.grid.w > 0u)) {
        let sky_depth = textureLoad(sky_admission_texture, pixel, int(cascade), 0);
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
    
    
    
    return textureSampleCompareLevel(
        local_shadow_texture,
        local_shadow_sampler,
        normalize(from_light),
        shadow_index,
        depth_ref - 0.0018
    );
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
    return weather_air_exposure(world);
}


float weather_air_exposure(float3 world) {
if ((settings.rain_occlusion.z <= 0.0 || settings.rain_occlusion.w <= 0.0)) {
        return 1.0;
    }
    let dimensions_u = textureDimensions(rain_occlusion_height, 0);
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
    let cover_y = textureLoad(rain_occlusion_height, pixel, 0).x;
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
    let strength_noise = textureSampleLevel(
        wind_noise,
        wind_noise_sampler,
        advected_root * 0.025,
        0.0
    ).x;
    var strength = lerp(0.25, 1.0, strength_noise);
    return strength * strength;
}


float open_air(float3 ray, float near, float far) {
let cell = settings.sky_min.w;
    if ((cell <= 0.0)) {
        return 1.0;
    }
    let steps = uint(clamp(ceil((far - near) / cell), 1.0, 4.0));
    let part = (far - near) / float(steps);
    
    let lod = log2(max(max(part, 0.03 * far) / cell, 1.0));
    var open = 0.0;
    for (var i = 0u; i < steps; i = i + 1u) {
        let world = settings.camera_pos_time.xyz + ray * (near + part * (float(i) + 0.5));
        let uvw = (world - settings.sky_min.xyz) * settings.sky_inv_size.xyz;
        if ((any(uvw.xz <= float2(0.0)) || any(uvw.xz >= float2(1.0)))) {
            open += 1.0;
        } else {
            open += textureSampleLevel(open_sky, open_sky_sampler, uvw.xzy, lod).x;
        }
    }
    return open / float(steps);
}


float fog_wind_density(float3 world) {
let wind_speed = length(settings.rain_wind.xy);
    if ((wind_speed <= 0.001)) {
        return 1.0;
    }

    let root_m = world.xz * JKA_TO_GODOT_METERS;
    let advected_root = root_m
        - weather_wind_offset_jka(settings.camera_pos_time.w) * JKA_TO_GODOT_METERS;
    let broad_noise = textureSampleLevel(
        wind_noise,
        wind_noise_sampler,
        advected_root * 0.0125,
        0.0
    ).x;

    
    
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
    let count = min(cluster.count, 64u);
    for (var i = 0u; i < count; i = i + 1u) {
        let light_index = cluster.indices[i];
        if ((light_index >= lighting_settings.values.y || light_index >= djk_length_dynamic_lights())) {
            continue;
        }
        let light = dynamic_lights[light_index];
        if (light.shape.w < -0.5) {continue;}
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
[numthreads(8, 8, 1)]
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
    
    let air_light = settings.rain_wind.z;

    var transmittance = 1.0;
    var scattering = float3(0.0);
    
    
    var sky_transmittance = 1.0;
    var sky_scattering = float3(0.0);
    var sky_rain_optical_depth = 0.0;
    var sky_snow_optical_depth = 0.0;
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
        var sky_fog_extinction = 0.0;
        if ((density_or_authored_scale > 1.0e-7)) {
            let wind_density = fog_wind_density(world) * open_air(ray, previous_depth, current_depth);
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
                let height_profile = exp(-(world.y + height_offset) * height_falloff);
                let height_density = clamp(height_profile, 0.20, 2.5);
                let density = density_or_authored_scale * height_density * wind_density;
                fog_extinction = density * segment_length;
                
                
                sky_fog_extinction = density_or_authored_scale * min(height_profile, 2.5)
                    * wind_density * segment_length;
            }
        }

        let local_fog = local_fog_segment(ray, previous_depth, current_depth);
        fog_extinction += local_fog.w;

        
        
        let sky_height = exp(-max(ray.y, 0.0) * midpoint_depth / PRECIPITATION_HAZE_HEIGHT);
        let rain_segment = rain_segment_extinction(
            world,
            midpoint_depth,
            segment_length,
            max(rain_optical_depth_limit - sky_rain_optical_depth, 0.0)
        );
        let rain_extinction = min(rain_segment, max(rain_optical_depth_limit - rain_optical_depth, 0.0));
        rain_optical_depth += rain_extinction;
        let sky_rain_extinction = rain_segment * sky_height;
        sky_rain_optical_depth += sky_rain_extinction;
        let snow_segment = snow_segment_extinction(
            world,
            midpoint_depth,
            segment_length,
            max(snow_optical_depth_limit - sky_snow_optical_depth, 0.0)
        );
        let snow_extinction = min(snow_segment, max(snow_optical_depth_limit - snow_optical_depth, 0.0));
        snow_optical_depth += snow_extinction;
        let sky_snow_extinction = snow_segment * sky_height;
        sky_snow_optical_depth += sky_snow_extinction;
        
        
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
        var lit_color = fog_color;
        if ((extinction > 1.0e-7)) {
            medium_color = (
                fog_color * max(fog_extinction - local_fog.w, 0.0)
                + local_fog.rgb
                + rain_color * rain_extinction
                + snow_color * snow_extinction
                
                
            ) / extinction;
            lit_color = medium_color
                - (rain_color * rain_extinction + snow_color * snow_extinction)
                    * ((1.0 - air_light) / extinction);
        }
        
        
        
        
        let ambient_scale = djk_select(0.28, 1.0, authored_depth > 0.001 || settings.rain_wind.w > 0.5);
        let ambient_scatter = lit_color * ambient_scale;
        let sun_scatter = lit_color * sun_color * phase * direct_visibility * (0.42 * sun_intensity);
        let local_light = local_light_scattering(gid, world, midpoint_depth, ray, float3(1.0), g);
        let local_scatter = medium_color * local_light;
        let source = ambient_scatter + sun_scatter + local_scatter;
        let integrated_step = source * (1.0 - step_transmittance)  ;
        scattering += transmittance * integrated_step;
        transmittance *= step_transmittance;

        let sky_extinction = sky_fog_extinction + sky_rain_extinction + sky_snow_extinction;
        if ((sky_extinction > 1.0e-7)) {
            let sky_step = exp(-sky_extinction);
            let sky_fog = fog_color * sky_fog_extinction;
            let sky_precipitation = rain_color * sky_rain_extinction + snow_color * sky_snow_extinction;
            let sky_light = ambient_scale + sun_color * phase * direct_visibility * (0.42 * sun_intensity);
            let sky_source = (sky_fog + sky_precipitation * air_light) * sky_light
                + (sky_fog + sky_precipitation) * local_light;
            sky_scattering += sky_transmittance * (sky_source / sky_extinction) * (1.0 - sky_step);
            sky_transmittance *= sky_step;
        }

        let index = slice * FROXEL_X * FROXEL_Y + gid.y * FROXEL_X + gid.x;
        integrated_fog[index] = float4(scattering, transmittance);
        previous_depth = current_depth;
    }
    
    integrated_fog[FROXEL_Z * FROXEL_X * FROXEL_Y + gid.y * FROXEL_X + gid.x] =
        float4(sky_scattering, sky_transmittance);
}
