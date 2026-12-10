// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.renderer.ninja_hvol.wgsl.hv_build_lighting_cache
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
uint2 djk_dimensions(TextureCubeArray<float> tex, uint lod = 0) { uint w,h,layers, levels; tex.GetDimensions(lod,w,h,layers,levels); return uint2(w,h); }
uint djk_layers(TextureCubeArray<float> tex) { uint w,h,layers,levels; tex.GetDimensions(0,w,h,layers,levels); return layers; }

[[vk::binding(3, 2)]] [vk::image_format("rgba16f")] RWTexture3D<float4> hv_cache_write;

struct NinjaFogVolume {
    float4 base_width;
    float4 height_cover_time;
    float4 sky_rgb;
    uint4 preset;
    float4 ground_bounds;
    float4 sim_centre;
};

[[vk::binding(0, 1)]] ConstantBuffer<NinjaFogVolume> ninja_fog;

float3 hv_box_centre() { return ninja_fog.sim_centre.xyz; }

float3x3 hv_box_axes() {
    return float3x3(float3(1.0, 0.0, 0.0), float3(0.0, 1.0, 0.0), float3(0.0, 0.0, 1.0));
}

static const float3 HV_EXTENT_CM = float3(3200.0, 1500.0, 3200.0);

static const float NINJA_CM_PER_MAP_UNIT = 2.54;

static const float3 HV_HALF_EXTENT = HV_EXTENT_CM / (2.0 * NINJA_CM_PER_MAP_UNIT);

float3 hv_box_half_extent() { return HV_HALF_EXTENT; }

float3 hv_from_uvw(float3 uvw) {
    return hv_box_centre() + mul(((2.0 * uvw - 1.0) * hv_box_half_extent()), hv_box_axes());
}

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

static const float HV_HEIGHT_SUPPORT_CM = 0.01 * 1500.0 + (0.05 + 0.01) * 3200.0;

bool hv_support(float3 world, float pad) {
    let ground = ninja_fog_ground_at(world);
    return ground.y > 0.0
        && abs(world.y - ground.x) <= HV_HEIGHT_SUPPORT_CM / NINJA_CM_PER_MAP_UNIT + pad;
}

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
    uint indices[64];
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

float phase_henyey_greenstein(float cos_theta, float g) {
    let g2 = g * g;
    let denominator = pow(max(1.0 + g2 - 2.0 * g * cos_theta, 1e-4), 1.5);
    return (1.0 - g2) / denominator;
}

float3 hv_local_light_scattering(uint3 froxel, float3 world, float depth, float3 ray) {

    let flags = lighting_settings.feature_flags;
    if (lighting_settings.values.x == 0u || lighting_settings.values.y == 0u
        || (flags.x == 0u && (flags.z & 0xffu) == 0u && (flags.z & 0x1000u) == 0u)) {
        return float3(0.0);
    }
    let cluster = cluster_for_froxel(froxel, depth);
    var result = float3(0.0);
    for (var i = 0u; i < min(cluster.count, 64u); i++) {
        let index = cluster.indices[i];
        if (index >= lighting_settings.values.y || index >= djk_count_dynamic_lights()) {
            continue;
        }
        let light = dynamic_lights[index];
        if (light.shape.w < -0.5 || light.shadow.y > 0.5) {
            continue;
        }
        var source = light.position_radius.xyz;

        if (light.emitter.w < -0.5 && light.shadow.w >= 0.5) {
            let half = light.emitter.xyz;
            let projection = clamp(dot(world - source, half) / max(dot(half, half), 1.0e-6), -1.0, 1.0);
            source += projection * half;
        }
        let to_light = source - world;
        let distance_to_light = length(to_light);
        if (distance_to_light <= 0.001 || distance_to_light >= max(light.position_radius.w, 1.0)) {
            continue;
        }
        let toward_light = to_light / distance_to_light;

        let fx_mode = (flags.z & 0x2000u) != 0u;
        let scaled_fx_intensity = light.color_intensity.a * select(fx_mode && light.shadow.y > -0.001, 1.0 / 2.43, 1.0);
        let intensity = select(light.shadow.w >= 0.5, clamp(scaled_fx_intensity, 0.0, 4.0), clamp(light.color_intensity.a / 300.0, 0.0, 4.0));
        result += light.color_intensity.rgb * intensity
            * local_light_attenuation(light, distance_to_light)
            * emitter_visibility(light, toward_light)
            * local_shadow_visibility(light, world)
            * phase_henyey_greenstein(dot(ray, toward_light), 0.0)
            * 0.16;
    }
    return result;
}

static const float HV_ISOTROPIC_PHASE = 1.0 / (4.0 * 3.141592653589793);

[shader("compute")]
[numthreads(4, 4, 4)]
void hv_build_lighting_cache(uint3 gid : SV_DispatchThreadID) {
    let size = djk_dimensions(hv_cache_write);
    if (any(gid >= size)) {
        return;
    }
    let uvw = (float3(gid) + 0.5) / float3(size);
    let world = hv_from_uvw(uvw);
    var light = float3(0.0);

    let pad = 2.0 * hv_box_half_extent().y / float(size.y);
    if (hv_support(world, pad)) {
        let to_point = world - nv.view.xyz;
        let radial = length(to_point);
        let ray = to_point / max(radial, 1.0e-4);
        if (settings.sun_direction_enabled.w > 0.5) {
            let intensity = clamp(settings.sun_color_intensity.w / 250.0, 0.0, 2.0);
            light += settings.sun_color_intensity.rgb * shadow_visibility(world, radial) * (0.42 * intensity);
        }

        let clip = mul(float4(world, 1.0), nv.view_proj);
        if (clip.w > 0.0) {
            let screen = clamp(clip.xy / clip.w * float2(0.5, -0.5) + 0.5,
                float2(0.0), float2(0.99999));
            let cell = uint2(screen * float2(float(FROXEL_X), float(FROXEL_Y)));
            light += hv_local_light_scattering(uint3(cell, 0u), world, radial, ray)
                / HV_ISOTROPIC_PHASE;
        }
    }
    djk_store(hv_cache_write, gid, float4(light, 0.0));
}
