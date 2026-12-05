// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.renderer.ninja_fog_volume.wgsl.ninja_light_scattering
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float4 DjkArray_float4_4[4];
typedef uint DjkArray_uint_32[32];
uint3 djk_dimensions(RWTexture3D<float4> tex) { uint w,h,d; tex.GetDimensions(w,h,d); return uint3(w,h,d); }
void djk_store(RWTexture3D<float4> tex, int3 coord, float4 val) { tex[coord] = val; }
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }
uint2 djk_dimensions(Texture2DArray<float> tex, uint lod = 0) { uint w,h,layers, levels; tex.GetDimensions(lod,w,h,layers,levels); return uint2(w,h); }
uint djk_layers(Texture2DArray<float> tex) { uint w,h,layers,levels; tex.GetDimensions(0,w,h,layers,levels); return layers; }
float djk_load(Texture2DArray<float> tex, int2 coord, int layer, int lod) { return tex.Load(int4(coord,layer,lod)); }
uint3 djk_dimensions(Texture3D<float4> tex, uint lod = 0) { uint w,h,d, levels; tex.GetDimensions(lod,w,h,d,levels); return uint3(w,h,d); }
float4 djk_load(Texture3D<float4> tex, int3 coord, int lod) { return tex.Load(int4(coord,lod)); }
uint2 djk_dimensions(TextureCubeArray<float> tex, uint lod = 0) { uint w,h,layers, levels; tex.GetDimensions(lod,w,h,layers,levels); return uint2(w,h); }
uint djk_layers(TextureCubeArray<float> tex) { uint w,h,layers,levels; tex.GetDimensions(0,w,h,layers,levels); return layers; }

struct NinjaVolumeParams {
    row_major float4x4 unjittered_inv_view_proj;
    row_major float4x4 prev_view_proj;
    row_major float4x4 view_proj;
    float4 jitter[4];
    uint4 grid;
    float4 grid_z;
    float4 view;
    float4 misc;
    uint4 frame;
};

[[vk::binding(0, 2)]] ConstantBuffer<NinjaVolumeParams> nv;

float nv_depth_from_zslice(float zslice) {
    return (exp2(zslice / nv.grid_z.z) - nv.grid_z.y) / nv.grid_z.x;
}

float3 nv_world_ray(float2 uv) {

    let ndc = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    var far = mul(ndc, nv.unjittered_inv_view_proj);
    far = far / max(abs(far.w), 1.0e-6);
    return normalize(far.xyz - nv.view.xyz);
}

float3 nv_forward() {
    return nv_world_ray(float2(0.5, 0.5));
}

float3 nv_cell_world(float3 grid_coordinate, float3 cell_offset) {
    let volume_uv = (grid_coordinate.xy + cell_offset.xy) / float2(nv.grid.xy);
    let scene_depth = nv_depth_from_zslice(max(grid_coordinate.z + cell_offset.z, 0.0));
    let ray = nv_world_ray(volume_uv);
    return nv.view.xyz + ray * (scene_depth / dot(ray, nv_forward()));
}

float nv_normalized_zslice(float scene_depth) {
    return log2(scene_depth * nv.grid_z.x + nv.grid_z.y) * nv.grid_z.z / float(nv.grid.z);
}

struct LocalFogVolume {
    float4 mins;
    float4 maxs;
    float4 color_depth;
};

struct FroxelSettings {
    row_major float4x4 inv_view_proj;
    float4 camera_pos_time;
    float4 sun_direction_enabled;
    float4 sun_color_intensity;
    float4 fog_params;
    float4 fog_color_anisotropy;
    float4 rain_params;
    float4 rain_occlusion;
    float4 rain_wind;
    row_major float4x4 shadow_view_proj[4];
    float4 split_depths;
    float4 shadow_params;
    uint4 grid;
    uint4 local_fog_count;
    LocalFogVolume local_fogs[16];
};

[[vk::binding(0, 0)]] ConstantBuffer<FroxelSettings> settings;

float phase_henyey_greenstein(float cos_theta, float g) {
    let g2 = g * g;
    let denominator = pow(max(1.0 + g2 - 2.0 * g * cos_theta, 1e-4), 1.5);
    return (1.0 - g2) / denominator;
}

[[vk::binding(2, 0)]] Texture2DArray<float> shadow_texture;

[[vk::binding(11, 0)]] Texture2DArray<float> sky_admission_texture;

float shadow_visibility(float3 world, float camera_depth) {
    if (settings.shadow_params.z < 0.5) {
        return 1.0;
    }
    var cascade = 0u;
    if (camera_depth > settings.split_depths.x) { cascade = 1u; }
    if (camera_depth > settings.split_depths.y) { cascade = 2u; }
    if (camera_depth > settings.split_depths.z) {
        if (settings.shadow_params.w < 0.5) { return 1.0; }
        cascade = 3u;
    }
    if (camera_depth > settings.split_depths[cascade]) { return 1.0; }
    let clip = mul(float4(world, 1.0), settings.shadow_view_proj[cascade]);
    if (clip.w <= 0.0) {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    let uv = float2(ndc.x * 0.5 + 0.5, -ndc.y * 0.5 + 0.5);
    if (
        uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0
        || ndc.z <= 0.0 || ndc.z >= 1.0
    ) {
        return 1.0;
    }
    let map_size = max(int(settings.shadow_params.x), 1);
    let pixel = int2(
        clamp(int(uv.x * float(map_size)), 0, map_size - 1),
        clamp(int(uv.y * float(map_size)), 0, map_size - 1)
    );
    var stored_depth = djk_load(shadow_texture, pixel, int(cascade), 0);
    if (settings.shadow_params.w > 0.5 && djk_layers(shadow_texture) >= 9u) { stored_depth = max(stored_depth,djk_load(shadow_texture,pixel,int(cascade)+5,0)); }
    if (settings.grid.w > 0u) {
        let sky_depth = djk_load(sky_admission_texture, pixel, int(cascade), 0);
        let reverse_z = settings.shadow_params.w > 0.5;
        let clear_depth = select(reverse_z, 0.0, 1.0);
        if (abs(sky_depth - clear_depth) < 0.000001) {
            return 0.0;
        }
        let receiver_depth = 0.5 + atan(ndc.z) / 3.14159265358979323846;
        let epsilon = 0.0005;
        let admitted = select(reverse_z, sky_depth >= receiver_depth - epsilon, sky_depth <= receiver_depth + epsilon);
        if (!admitted) {
            return 0.0;
        }
    }
    if (settings.shadow_params.w > 0.5) {
        return select(ndc.z >= stored_depth, 1.0, 0.18);
    }
    return select(ndc.z - settings.shadow_params.y <= stored_depth, 1.0, 0.18);
}

static const uint FROXEL_X = 80u;

static const uint FROXEL_Y = 45u;

struct LightingSettings {
    uint4 values;
    uint4 local_shadows;
    uint4 feature_flags;
    float4 map_ambient;
    float4 map_minlight;
};

[[vk::binding(5, 0)]] ConstantBuffer<LightingSettings> lighting_settings;

struct ClusterRecord {
    uint count;
    uint indices[32];
};

static const uint CLUSTER_X = 16u;

static const uint CLUSTER_Y = 9u;

static const float CLUSTER_NEAR = 1.0;

static const float CLUSTER_FAR = 65536.0;

static const uint CLUSTER_Z = 24u;

[[vk::binding(4, 0)]] StructuredBuffer<ClusterRecord> light_clusters;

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

struct PointLight {
    float4 position_radius;
    float4 color_intensity;
    float4 emitter;
    float4 shape;
    float4 shadow;
};

[[vk::binding(3, 0)]] StructuredBuffer<PointLight> dynamic_lights;
uint djk_count_dynamic_lights() { uint count,stride; dynamic_lights.GetDimensions(count,stride); return count; }

float local_light_attenuation(PointLight light, float distance_to_light) {
    let radius = max(light.position_radius.w, 1.0);
    if (light.shadow.y < 0.0) {

        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    if (light.shadow.y > 1.5) {
        let safe_distance = max(distance_to_light, 16.0);
        let reference_distance = max(radius * 0.25, 24.0);
        return min((reference_distance * reference_distance) / (safe_distance * safe_distance), 1.0)
            * edge;
    }
    if (light.shadow.y > 0.5) {
        return edge;
    }
    return edge * edge;
}

float emitter_visibility(PointLight light, float3 direction_to_light) {

    if (light.shadow.w >= 0.5 && light.emitter.w > 2.5) {
        let cone_cos = dot(normalize(light.emitter.xyz), -direction_to_light);
        let inner = clamp(light.shape.x, -1.0, 1.0);
        let outer = clamp(light.shape.y, -1.0, inner);
        if (inner - outer <= 1.0e-5) {
            return select(cone_cos >= inner, 1.0, 0.0);
        }
        return smoothstep(outer, inner, cone_cos);
    }
    if (light.emitter.w < 0.5) {
        return 1.0;
    }
    let facing = dot(normalize(light.emitter.xyz), -direction_to_light);
    if (light.emitter.w > 1.5) {
        return abs(facing);
    }
    return max(facing, 0.0);
}

static const float LOCAL_SHADOW_NEAR = 4.0;

[[vk::binding(6, 0)]] TextureCubeArray<float> local_shadow_texture;

[[vk::binding(7, 0)]] SamplerComparisonState local_shadow_sampler;

float local_shadow_visibility(PointLight light, float3 world) {
    if (lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5) {
        return 1.0;
    }
    let from_light = world - light.position_radius.xyz;
    let radial_distance = length(from_light);
    let far_plane = max(light.position_radius.w, LOCAL_SHADOW_NEAR + 1.0);
    if (radial_distance <= LOCAL_SHADOW_NEAR || radial_distance >= far_plane) {
        return 1.0;
    }
    let abs_delta = abs(from_light);
    let major_distance = max(max(abs_delta.x, abs_delta.y), abs_delta.z);
    if (major_distance <= LOCAL_SHADOW_NEAR) {
        return 1.0;
    }
    let depth_ref = far_plane / (far_plane - LOCAL_SHADOW_NEAR)
        - (far_plane * LOCAL_SHADOW_NEAR)
            / ((far_plane - LOCAL_SHADOW_NEAR) * major_distance);
    let shadow_index = uint(light.shadow.x - 1.0);

    return local_shadow_texture.SampleCmpLevelZero(local_shadow_sampler, float4(normalize(from_light), float(shadow_index)), depth_ref - 0.0018);
}

float3 local_light_scattering(uint3 gid, float3 world, float camera_depth, float3 view_ray, float3 fog_color, float g) {
    if (lighting_settings.values.x == 0u || lighting_settings.values.y == 0u
        || (lighting_settings.feature_flags.x == 0u && (lighting_settings.feature_flags.z & 0xffu) == 0u)) {
        return float3(0.0);
    }
    let cluster = cluster_for_froxel(gid, camera_depth);
    var result = float3(0.0);
    let count = min(cluster.count, 32u);
    for (var i = 0u; i < count; i = i + 1u) {
        let light_index = cluster.indices[i];
        if (light_index >= lighting_settings.values.y || light_index >= djk_count_dynamic_lights()) {
            continue;
        }
        let light = dynamic_lights[light_index];
        if (light.shape.w < -0.5) {continue;}
        if (light.shadow.y > 0.5) {

            continue;
        }
        let to_light = light.position_radius.xyz - world;
        let distance_to_light = length(to_light);
        let radius = max(light.position_radius.w, 1.0);
        if (distance_to_light <= 0.001 || distance_to_light >= radius) {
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

float3 nv_host_lighting(float3 world, uint3 grid_coordinate) {
    let eye = nv.view.xyz;
    let to_point = world - eye;
    let radial = length(to_point);
    let ray = to_point / max(radial, 1.0e-4);
    let g = nv.misc.w;
    let ambient_scale = select(settings.fog_params.w > 0.001, 1.0, 0.28);
    var light = float3(ambient_scale);
    if (settings.sun_direction_enabled.w > 0.5) {
        let sun_direction = normalize(settings.sun_direction_enabled.xyz);
        let sun_intensity = clamp(settings.sun_color_intensity.w / 250.0, 0.0, 2.0);
        let phase = phase_henyey_greenstein(dot(ray, -sun_direction), g);
        light += settings.sun_color_intensity.rgb * phase
            * shadow_visibility(world, radial) * (0.42 * sun_intensity);
    }
    let froxel = uint3(
        min(grid_coordinate.x * FROXEL_X / nv.grid.x, FROXEL_X - 1u),
        min(grid_coordinate.y * FROXEL_Y / nv.grid.y, FROXEL_Y - 1u),
        0u);
    light += local_light_scattering(froxel, world, radial, ray, float3(1.0), g);
    return light;
}

struct NinjaFogSample {
    float extinction;
    float3 albedo;
    float3 emission;
};
NinjaFogSample make_NinjaFogSample(float a0, float3 a1, float3 a2) { NinjaFogSample result; result.extinction = a0; result.albedo = a1; result.emission = a2; return result; }

struct NinjaFogVolume {
    float4 base_width;
    float4 height_cover_time;
    float4 sky_rgb;
    uint4 preset;
    float4 ground_bounds;
    float4 sim_centre;
};

[[vk::binding(0, 1)]] ConstantBuffer<NinjaFogVolume> ninja_fog;

[[vk::binding(7, 1)]] Texture2D<float4> ninja_fog_ground;

float2 ninja_fog_ground_at(float3 world) {
    let base = ninja_fog.base_width.xyz;
    let cover = ninja_fog.height_cover_time.y;
    let uv = (float2(world.x, -world.z) - ninja_fog.ground_bounds.zw) / cover + 0.5;
    if (any(uv < float2(0.0)) || any(uv > float2(1.0))) {
        return float2(0.0);
    }

    let size = djk_dimensions(ninja_fog_ground);
    let grid = uv * float2(size);
    let cell = min(uint2(grid), size - 1u);
    let plane = djk_load(ninja_fog_ground, cell, 0);
    if (plane.z <= 0.0) {
        return float2(0.0);
    }
    let offset = (grid - float2(cell) - 0.5) * (cover / float2(size));
    let height = base.y + plane.w - dot(plane.xy, offset) / plane.z;
    return float2(height, 1.0);
}

static const float NINJA_CM_PER_MAP_UNIT = 2.54;

[[vk::binding(1, 1)]] Texture2D<float4> ninja_fog_vd;

[[vk::binding(5, 1)]] SamplerState ninja_fog_clamp;

NinjaFogSample ninja_mist_sample(float extinction, float3 albedo, float3 emission) {
    return make_NinjaFogSample(clamp(extinction, 0.0, 65000.0),
        clamp(albedo, float3(0.0), float3(1.0)),
        clamp(emission, float3(0.0), float3(65000.0)));
}

[[vk::binding(3, 1)]] Texture3D<float4> ninja_fog_noise1;

[[vk::binding(6, 1)]] SamplerState ninja_fog_wrap;

float ninja_mist_flow(float3 coord, float3 dx, float3 dy, float3 scale, float2 velocity, float strength, float speed, float time) {
    let root = sqrt(scale);
    let phase = frac(time * (speed * 0.7) * root);
    let next = frac(phase + float3(0.5));
    let displacement = -float3(velocity, 0.0) * root * (0.5 * 0.8 * strength);
    let a = ninja_fog_noise1.SampleGrad(ninja_fog_wrap, coord + displacement * (phase - 0.5), dx, dy).r;
    let b = ninja_fog_noise1.SampleGrad(ninja_fog_wrap, coord + displacement * (next - 0.5), dx, dy).r;
    return lerp(a, b, abs(phase.x * 2.0 - 1.0));
}

float ninja_fog_pow(float v, float p) {

    if (v <= 2.980233e-8) {
        return 0.0;
    }
    return pow(v, p);
}

[[vk::binding(8, 1)]] Texture2D<float4> ninja_mist_passive_density;

[[vk::binding(9, 1)]] Texture2D<float4> ninja_mist_passive_velocity;

NinjaFogSample ninja_mist_material(float3 world, float ground, float3 eye, float3 sun, float3 ddx, float3 ddy, bool hvol) {
    let axes = float3(1.0, -1.0, 1.0) * NINJA_CM_PER_MAP_UNIT;
    let p = mul(axes, world.xzy);
    let dx = mul(axes, ddx.xzy);
    let dy = mul(axes, ddy.xzy);
    let local = mul(axes, (world - ninja_fog.sim_centre.xyz).xzy);
    let height = (world.y - ground) * NINJA_CM_PER_MAP_UNIT;
    let time = ninja_fog.height_cover_time.z;
    let sky = ninja_fog.sky_rgb.xyz;
    let grey = float3((sky.r + sky.g + sky.b) / 3.0);

    if (hvol) {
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
        if (volume <= 0.0 || edge <= 0.0) {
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

float ninja_fog_sat(float v) {
    return clamp(v, 0.0, 1.0);
}

float ninja_fog_edge(float2 uv) {

    let delta = abs(2.0 * uv - float2(1.0));
    return ninja_fog_sat((1.0 - max(delta.x, delta.y)) / 0.2 - 0.01);
}

[[vk::binding(2, 1)]] Texture2D<float4> ninja_fog_height;

struct NinjaFogNoise {
    float3 scale;
    float3 drift;
    float strength;
    float speed;
    float density_weight;
};
NinjaFogNoise make_NinjaFogNoise(float3 a0, float3 a1, float a2, float a3, float a4) { NinjaFogNoise result; result.scale = a0; result.drift = a1; result.strength = a2; result.speed = a3; result.density_weight = a4; return result; }

static const float NINJA_FOG_EMITTER_EXTENTS_CM = 20000.0;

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

[[vk::binding(4, 1)]] Texture3D<float4> ninja_fog_noise2;

NinjaFogSample ninja_fog_density(float3 world_cm, float3 eye_cm, float3 base_cm, float width_cm, float height_cm, float time, uint preset, float3 sky_rgb, float3 light_direction, bool extend, float3 world_ddx_cm, float3 world_ddy_cm) {
    let plastic = preset == 1u;
    let scattered = preset == 2u;
    let position = (world_cm - base_cm).xzy * float3(1.0, -1.0, 1.0);
    let world = world_cm.xzy * float3(1.0, -1.0, 1.0);
    let world_ddx = world_ddx_cm.xzy * float3(1.0, -1.0, 1.0);
    let world_ddy = world_ddy_cm.xzy * float3(1.0, -1.0, 1.0);

    let uv = position.xy / width_cm + float2(0.505);
    let edge = ninja_fog_edge(uv);
    let passive_density = select(plastic, 0.5, 0.625);
    var density = select(extend, passive_density, 0.0);
    var velocity = float3(0.0);
    var vd = float4(0.0);
    if (edge > 0.0) {
        vd = ninja_fog_vd.SampleLevel(ninja_fog_clamp, uv, 0.0);
        density = lerp(density, vd.b, edge);

        velocity = float3(vd.rg * edge, 0.0);
    }

    let height = ninja_fog_height.SampleLevel(ninja_fog_wrap, world.xy * (0.012 * 0.01), 0.0).r - 0.5;
    let height_with_offset = height + select(plastic, 0.001, 0.0);
    let z = position.z * 0.01 + 0.005 - height_with_offset;
    let soften = select(plastic || scattered, 1.0, 1.4);
    let density_power = select(plastic, 0.4, select(scattered, 1.0, 0.5));
    let density_mult = select(scattered, 1.5, 3.0);
    let volume = density_mult * ninja_fog_pow(density, density_power)
        * (1.0 - ninja_fog_sat((abs(z) - 0.1 * density + 0.5 * soften) / soften));

    var noise1 = make_NinjaFogNoise(float3(4.0), float3(0.004, -0.008, 0.0), 0.2, 0.5, 1.0);
    var noise2 = make_NinjaFogNoise(float3(40.0), float3(0.1, -0.1, 0.0), 0.2, 0.25, 0.5);
    var noise1_hardness = 0.9;
    var noise1_offset = 0.0;
    var noise1_fade = 0.0;
    var noise2_power = -1.0;
    var noise2_offset = 0.0;
    var noise2_fade = 0.0;
    if (plastic) {
        noise1 = make_NinjaFogNoise(float3(8.0, 8.0, 0.8), float3(0.05, -0.02, -0.02), 0.2, 0.2, -1.0);
        noise1_hardness = 1.3;
        noise1_offset = -1.4;
        noise1_fade = 0.5;
    } else if (scattered) {
        noise1 = make_NinjaFogNoise(float3(2.0), float3(0.006, -0.03, 0.0), 0.1, 0.5, 0.1);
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
    if (!plastic) {
        let n2 = ninja_fog_flow_noise(ninja_fog_noise2, world, velocity, density, time, noise2, world_ddx, world_ddy);
        raw_noise += lerp(1.0 - (ninja_fog_pow(n2, noise2_power) + noise2_offset), 0.0, noise2_fade);
    }
    var noised = volume - raw_noise;
    let gradient = ninja_fog_sat(1.0 - select(plastic || scattered, 1.0, 0.5)
        * ((0.1 + soften) * 0.5 - z) / (0.1 + soften));
    var albedo = float3(1.0, 0.969737, 0.822610);
    var ambient_color = float3(0.411458);
    var fade_offset = select(scattered, 3.0, 1.0);
    if (plastic) {

        let cover_width = select(extend, max(width_cm, 20000.0), width_cm);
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
    let support = select(extend, 1.0, edge);
    let fade = select(inside_height, ninja_fog_sat(fade_offset - z) * support, 0.0);
    let grey_sky = dot(sky_rgb, float3(1.0 / 3.0));
    let emission = 2.0 * ambient_color * noised * gradient * lerp(float3(grey_sky), sky_rgb, 0.5) * fade;
    return make_NinjaFogSample(
        clamp(noised * fade, 0.0, 65000.0),
        clamp(albedo, float3(0.0), float3(1.0)),
        clamp(emission, float3(0.0), float3(65000.0))
    );
}

NinjaFogSample ninja_fog_sample(float3 world, float3 eye, float3 sun_direction, float3 world_ddx, float3 world_ddy) {
    let ground = ninja_fog_ground_at(world);
    let empty = make_NinjaFogSample(0.0, float3(0.0), float3(0.0));
    if (ground.y == 0.0) {
        return empty;
    }
    if (ninja_fog.preset.x == 3u) {
        return ninja_mist_material(world, ground.x, eye, -sun_direction, world_ddx, world_ddy, false);
    }
    let base = float3(ninja_fog.base_width.x, ground.x, ninja_fog.base_width.z);
    let height = ninja_fog.height_cover_time.x;
    if (world.y < base.y || world.y > base.y + height) {
        return empty;
    }
    return ninja_fog_density(
        world * NINJA_CM_PER_MAP_UNIT, eye * NINJA_CM_PER_MAP_UNIT,
        base * NINJA_CM_PER_MAP_UNIT, ninja_fog.base_width.w * NINJA_CM_PER_MAP_UNIT,
        height * NINJA_CM_PER_MAP_UNIT, ninja_fog.height_cover_time.z, ninja_fog.preset.x,
        ninja_fog.sky_rgb.xyz, -sun_direction, true,
        world_ddx * NINJA_CM_PER_MAP_UNIT, world_ddy * NINJA_CM_PER_MAP_UNIT);
}

[[vk::binding(1, 2)]] Texture3D<float4> nv_history;

[[vk::binding(2, 2)]] SamplerState nv_history_sampler;

[[vk::binding(3, 2)]] [vk::image_format("rgba16f")] RWTexture3D<float4> nv_light_scattering;

[shader("compute")]
[numthreads(4, 4, 4)]
void ninja_light_scattering(uint3 gid : SV_DispatchThreadID) {
    if (any(gid >= nv.grid.xyz)) {
        return;
    }
    let cell = float3(gid);

    let centre = nv_cell_world(cell, float3(0.5));
    let prev_clip = mul(float4(centre, 1.0), nv.prev_view_proj);
    let prev_ndc = prev_clip.xy / prev_clip.w;
    let history_uv = float3(
        prev_ndc * float2(0.5, -0.5) + 0.5,
        nv_normalized_zslice(prev_clip.w));
    var history_alpha = nv.grid_z.w;
    if (prev_clip.w <= 0.0 || any(history_uv < float3(0.0)) || any(history_uv >= float3(1.0))) {
        history_alpha = 0.0;
    }

    let samples = select(history_alpha < 0.001, nv.grid.w, 1u);

    var lighting = float3(0.0);
    for (var sample_index = 0u; sample_index < samples; sample_index = sample_index + 1u) {
        let world = nv_cell_world(cell, nv.jitter[sample_index].xyz);
        lighting += nv_host_lighting(world, gid);
    }
    lighting /= float(samples);

    let voxel_offset = float3(0.5, 0.5, nv.jitter[0].z);
    let voxel = nv_cell_world(cell, voxel_offset);
    let ddx = nv_cell_world(cell + float3(1.0, 0.0, 0.0), voxel_offset) - voxel;
    let ddy = nv_cell_world(cell + float3(0.0, 1.0, 0.0), voxel_offset) - voxel;
    let eye = nv.view.xyz;
    let sun_direction = normalize(settings.sun_direction_enabled.xyz);
    let material = ninja_fog_sample(voxel, eye, sun_direction, ddx, ddy);

    let view_depth = dot(voxel - eye, nv_forward());
    let fade_start = 0.6;
    let slice_fade = 1.0 - clamp((view_depth / nv.view.w - fade_start) / (1.0 - fade_start), 0.0, 1.0);
    let scale = (NINJA_CM_PER_MAP_UNIT / 100.0) * slice_fade * slice_fade * slice_fade;
    let extinction = material.extinction * scale;
    let scattering = material.albedo * extinction;
    let emissive = material.emission * scale;

    var scattering_and_extinction = float4(lighting * scattering + emissive, extinction);
    if (history_alpha > 0.0) {
        let history = nv_history.SampleLevel(nv_history_sampler, history_uv, 0.0);
        scattering_and_extinction = lerp(scattering_and_extinction, history, history_alpha);
    }

    let finite = (scattering_and_extinction == scattering_and_extinction)
        & (abs(scattering_and_extinction) < float4(65000.0));
    djk_store(nv_light_scattering, gid, select(finite, max(scattering_and_extinction, float4(0.0)), float4(0.0)));
}
