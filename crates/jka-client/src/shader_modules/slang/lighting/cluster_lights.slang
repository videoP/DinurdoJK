// WP03 source port; original WGSL remains authoritative until validation.
#include "abi.slang"
static const uint CLUSTER_X = 16u;
static const uint CLUSTER_Y = 9u;
static const uint CLUSTER_Z = 24u;
static const uint CLUSTER_COUNT = CLUSTER_X * CLUSTER_Y * CLUSTER_Z;
static const uint MAX_CLUSTER_LIGHTS = 32u;
static const float CLUSTER_NEAR = 1.0;
static const float CLUSTER_FAR = 65536.0;

struct Camera {
    float4 view_proj[4];
    float4 camera_pos_time;
};

struct PointLight {
    float4 position_radius;
    float4 color_intensity;
    float4 emitter; // xyz normal/direction; w: -1 segment, 0 point, 1/2 area, 3 spot
    float4 shape;   // spot: x inner cone cos, y outer cone cos
    float4 shadow;
};


struct ClusterRecord {
    uint count;
    uint indices[32];
};


struct LightingSettings {
    uint4 values; // enabled, light count, viewport width, viewport height
    uint4 local_shadows; // enabled, shadowed count, cubemap size, reserved
    uint4 feature_flags; // area lights, voxel/probe GI, point cluster mode: 0 off / 1 full / 2 transient-only, reserved
    float4 map_ambient; // source-.map q3map2 ambient RGB; unused by compute/fog consumers
    float4 map_minlight; // source-.map q3map2 minlight RGB; unused by compute/fog consumers
};

[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] StructuredBuffer<PointLight> lights : register(t0, space1);
[[vk::binding(1, 1)]] RWStructuredBuffer<ClusterRecord> clusters : register(u1, space1);
[[vk::binding(2, 1)]] ConstantBuffer<LightingSettings> settings : register(b2, space1);

float z_boundary(uint slice) {
    let t = float(slice) / float(CLUSTER_Z);
    return CLUSTER_NEAR * pow(CLUSTER_FAR / CLUSTER_NEAR, t);
}

float3 projected_uv(float3 world) {
    let clip = project(camera.view_proj, float4(world, 1.0));
    if (clip.w <= 0.0001) {
        return float3(-10.0, -10.0, -1.0);
    }
    let ndc = clip.xyz / clip.w;
    return float3(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, ndc.z);
}

bool light_overlaps_tile(PointLight light, uint tile_x, uint tile_y) {
    let center = light.position_radius.xyz;
    var radius = light.position_radius.w;
    if (light.emitter.w < -0.5 && light.shadow.w >= 0.5) {
        radius += length(light.emitter.xyz);
    }
    let to_light = center - camera.camera_pos_time.xyz;
    if (length(to_light) <= radius) {
        return true;
    }

    var uv_min = float2(1.0, 1.0);
    var uv_max = float2(0.0, 0.0);
    var any_front = false;
    float3 offsets[6] = {
        float3(radius, 0.0, 0.0), float3(-radius, 0.0, 0.0),
        float3(0.0, radius, 0.0), float3(0.0, -radius, 0.0),
        float3(0.0, 0.0, radius), float3(0.0, 0.0, -radius)
    };
    for (uint i = 0u; i < 6u; i += 1u) {
        let projected = projected_uv(center + offsets[i]);
        if (projected.z >= 0.0) {
            any_front = true;
            uv_min = min(uv_min, projected.xy);
            uv_max = max(uv_max, projected.xy);
        }
    }
    let projected_center = projected_uv(center);
    if (projected_center.z >= 0.0) {
        any_front = true;
        uv_min = min(uv_min, projected_center.xy);
        uv_max = max(uv_max, projected_center.xy);
    }
    if (!any_front) {
        return false;
    }

    // Slightly inflate the projected bounds to keep the approximation
    // conservative near tile boundaries.
    let margin = float2(1.0 / float(CLUSTER_X), 1.0 / float(CLUSTER_Y));
    uv_min = clamp(uv_min - margin, float2(0.0), float2(1.0));
    uv_max = clamp(uv_max + margin, float2(0.0), float2(1.0));
    let tile_min = float2(float(tile_x) / float(CLUSTER_X), float(tile_y) / float(CLUSTER_Y));
    let tile_max = float2(float(tile_x + 1u) / float(CLUSTER_X), float(tile_y + 1u) / float(CLUSTER_Y));
    return uv_max.x >= tile_min.x && uv_min.x <= tile_max.x
        && uv_max.y >= tile_min.y && uv_min.y <= tile_max.y;
}

[shader("compute")] [numthreads(64, 1, 1)]
void cs_main(uint3 gid : SV_DispatchThreadID) {
    let cluster_index = gid.x;
    if (cluster_index >= CLUSTER_COUNT) {
        return;
    }

    clusters[cluster_index].count = 0u;
    if (settings.values.x == 0u) {
        return;
    }

    let slice_area = CLUSTER_X * CLUSTER_Y;
    let slice = cluster_index / slice_area;
    let within_slice = cluster_index - slice * slice_area;
    let tile_y = within_slice / CLUSTER_X;
    let tile_x = within_slice - tile_y * CLUSTER_X;
    let z_min = z_boundary(slice);
    let z_max = z_boundary(slice + 1u);
    let light_count = min(settings.values.y, countOf(lights));

    // Source ordering: gameplay/authored FX -> static map lights -> inferred
    // promoted FX. A 32-light cluster must never lose an existing light just
    // because many tiny particles requested promotion.
    let transient_start = min(settings.local_shadows.w, light_count);
    let promoted_start = clamp(settings.feature_flags.z >> 16u, transient_start, light_count);
    let priority_count = promoted_start - transient_start;
    var count = 0u;
    for (uint iteration = 0u; iteration < light_count; iteration += 1u) {
        uint light_index;
        if (iteration < priority_count) {
            light_index = transient_start + iteration;
        } else if (iteration < promoted_start) {
            light_index = iteration - priority_count;
        } else {
            light_index = iteration;
        }
        let light = lights[light_index];
        if (light.shape.w < -0.5) {continue;}
        let is_area = light.emitter.w > 0.5 && light.emitter.w < 2.5;
        if (is_area) {
            if (settings.feature_flags.x == 0u) {
                continue;
            }
        } else {
            let point_mode = settings.feature_flags.z & 0xffu;
            // The HVOL-only bit permits a transient list in Legacy/Vertex
            // without enabling clustered lighting for BSP surfaces.
            let hvol_runtime = (settings.feature_flags.z & 0x1000u) != 0u;
            if (point_mode == 0u && !hvol_runtime) {
                continue;
            }
            // Lite, and HVOL's Legacy/Vertex fallback, exclude static points.
            if ((point_mode == 2u || point_mode == 0u) && light.shadow.w < 0.5) {
                continue;
            }
        }
        // A segment may illuminate receivers beyond the midpoint sphere.
        // Enclose every sampled point's influence sphere in the cluster bounds.
        var radius = light.position_radius.w;
        if (light.emitter.w < -0.5 && light.shadow.w >= 0.5) {
            radius += length(light.emitter.xyz);
        }
        let distance_to_light = distance(camera.camera_pos_time.xyz, light.position_radius.xyz);
        if (distance_to_light + radius < z_min || distance_to_light - radius > z_max) {
            continue;
        }
        if (!light_overlaps_tile(light, tile_x, tile_y)) {
            continue;
        }
        if (count < MAX_CLUSTER_LIGHTS) {
            clusters[cluster_index].indices[count] = light_index;
            count += 1u;
        }
    }
    clusters[cluster_index].count = count;
}

