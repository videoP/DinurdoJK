// Clustered light builder. Loaded by renderer/screen_slang.rs; cluster_lights.wgsl
// is the fallback and must match.
#include "abi.slang"
static const uint CLUSTER_X = 16u;
static const uint CLUSTER_Y = 9u;
static const uint CLUSTER_Z = 24u;
static const uint CLUSTER_COUNT = CLUSTER_X * CLUSTER_Y * CLUSTER_Z;
static const uint MAX_CLUSTER_LIGHTS = 64u;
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
    uint indices[64];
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

float tile_plane_distance(float4 plane, float3 pos) {
    return (dot(plane.xyz, pos) + plane.w) / max(length(plane.xyz), 1.0e-12);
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

    // Exact sphere test against the tile's four side planes, taken from
    // view_proj rows (Gribb-Hartmann). Projecting six points on the sphere
    // underestimated the screen footprint of large lights near or beside the
    // camera and dropped points behind it, so tiles just outside that box
    // lost the light: hard screen-tile blocks that moved with the view.
    let r0 = float4(camera.view_proj[0].x, camera.view_proj[1].x, camera.view_proj[2].x, camera.view_proj[3].x);
    let r1 = float4(camera.view_proj[0].y, camera.view_proj[1].y, camera.view_proj[2].y, camera.view_proj[3].y);
    let r3 = float4(camera.view_proj[0].w, camera.view_proj[1].w, camera.view_proj[2].w, camera.view_proj[3].w);
    let x0 = float(tile_x) / float(CLUSTER_X) * 2.0 - 1.0;
    let x1 = float(tile_x + 1u) / float(CLUSTER_X) * 2.0 - 1.0;
    let y1 = 1.0 - float(tile_y) / float(CLUSTER_Y) * 2.0;
    let y0 = 1.0 - float(tile_y + 1u) / float(CLUSTER_Y) * 2.0;
    return tile_plane_distance(r0 - x0 * r3, center) >= -radius
        && tile_plane_distance(x1 * r3 - r0, center) >= -radius
        && tile_plane_distance(r1 - y0 * r3, center) >= -radius
        && tile_plane_distance(y1 * r3 - r1, center) >= -radius;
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
    // A full cluster keeps the strongest lights near this cluster instead of
    // the first 32 in index order (see cluster_lights.wgsl).
    let z_mid = 0.5 * (z_min + z_max);
    let tile_uv = float2((float(tile_x) + 0.5) / float(CLUSTER_X), (float(tile_y) + 0.5) / float(CLUSTER_Y));
    let focal = float2(
        length(float3(camera.view_proj[0].x, camera.view_proj[1].x, camera.view_proj[2].x)),
        length(float3(camera.view_proj[0].y, camera.view_proj[1].y, camera.view_proj[2].y))
    );
    float weights[64];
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
        float weight = 3.0e38;
        if (iteration >= priority_count) {
            let projected = projected_uv(light.position_radius.xyz);
            float lateral = 1.0e6;
            if (projected.z >= 0.0) {
                lateral = length((projected.xy - tile_uv) * 2.0 * z_mid / max(focal, float2(1.0e-4)));
            }
            let depth_gap = distance_to_light - z_mid;
            let gap = max(sqrt(lateral * lateral + depth_gap * depth_gap) - radius * 0.25, 1.0);
            let luminance = dot(abs(light.color_intensity.rgb), float3(0.2126, 0.7152, 0.0722));
            let fade = clamp(1.0 - gap / max(radius, 1.0), 0.0, 1.0);
            weight = luminance * max(abs(light.color_intensity.a), 1.0e-3) * fade * fade * radius / gap;
        }
        if (count < MAX_CLUSTER_LIGHTS) {
            clusters[cluster_index].indices[count] = light_index;
            weights[count] = weight;
            count += 1u;
        } else {
            uint weakest = 0u;
            for (uint slot = 1u; slot < MAX_CLUSTER_LIGHTS; slot += 1u) {
                if (weights[slot] < weights[weakest]) { weakest = slot; }
            }
            if (weight > weights[weakest]) {
                clusters[cluster_index].indices[weakest] = light_index;
                weights[weakest] = weight;
            }
        }
    }
    clusters[cluster_index].count = count;
}

