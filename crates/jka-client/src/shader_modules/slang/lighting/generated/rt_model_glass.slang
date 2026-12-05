// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
#include "generated_abi.slang"
#include "rt_bindings_g3.slang"
struct LightingSettings {
    uint4 values;
    uint4 local_shadows;
    uint4 feature_flags;
    float4 map_ambient;
    float4 map_minlight;
    float4 baked_sun_direction_strength;
    float4 baked_sun_radiance;
    column_major float4x4 original_sun_shadow_view_proj;
    float4 original_sun_shadow_params;
    float4 baked_indirect_adjust;
    float4 baked_indirect_curve;
    uint4 baked_sun_debug_mode;
    float4 runtime_sun_direction;
    float4 runtime_sun_radiance;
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
[[vk::binding(0,2)]] StructuredBuffer<PointLight> dynamic_lights : register(t0, space2);
[[vk::binding(1,2)]] StructuredBuffer<ClusterRecord> light_clusters : register(t1, space2);
[[vk::binding(2,2)]] ConstantBuffer<LightingSettings> lighting_settings : register(b2, space2);
[[vk::binding(4,2)]] TextureCubeArray<float> local_shadow_texture : register(t4, space2);
[[vk::binding(5,2)]] SamplerComparisonState local_shadow_sampler : register(s5, space2);
static const bool ENABLE_LOCAL_SHADOWS =true;
static const bool ENABLE_RAY_TRACED_SHADOWS =true;
static const bool ENABLE_CLUSTERED_LITE_DLIGHTS =false;

static const uint CLUSTER_X = 16u;
static const uint CLUSTER_Y = 9u;
static const uint CLUSTER_Z = 24u;
static const float CLUSTER_NEAR = 1.0;
static const float CLUSTER_FAR = 65536.0;
static const float LOCAL_SHADOW_NEAR = 4.0;
struct RasterGlassTriangle {
    float4 a;
    float4 b;
    float4 c;
    float4 color_a;
    float4 color_b;
    float4 color_c;
};
struct RasterGlassSlot {
    uint4 header;
    RasterGlassTriangle triangles[64];
};
[[vk::binding(17,2)]] StructuredBuffer<RasterGlassSlot> raster_glass_slots : register(t17, space2);
float3 raster_glass_throughput(PointLight light, float3 receiver) {
    if ((lighting_settings.feature_flags.z & 0x200u) == 0u
        || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5) {
        return float3(1.0);
    }
    let slot_index = uint(light.shadow.x - 1.0);
    if (slot_index >= djkCount(raster_glass_slots)) { return float3(1.0); }
    let count = min(raster_glass_slots[slot_index].header.x, 64u);
    if (count == 0u) { return float3(1.0); }
    let ray = receiver - light.position_radius.xyz;
    let distance = length(ray);
    if (distance < 0.5 || distance > light.position_radius.w) { return float3(1.0); }
    let direction = ray / distance;
    var throughput = float3(1.0);
    for (uint i = 0u; i < count; i += 1u) {
        let triangle = raster_glass_slots[slot_index].triangles[i];
        let e1 = triangle.b.xyz - triangle.a.xyz;
        let e2 = triangle.c.xyz - triangle.a.xyz;
        let p = cross(direction, e2);
        let determinant = dot(e1, p);
        if (abs(determinant) <= 0.0000001) { continue; }
        let inv = 1.0 / determinant;
        let t = light.position_radius.xyz - triangle.a.xyz;
        let u = dot(t, p) * inv;
        if (u < 0.00001 || u > 0.99999) { continue; }
        let q = cross(t, e1);
        let v = dot(direction, q) * inv;
        if (v < 0.00001 || u + v > 0.99999) { continue; }
        let hit = dot(e2, q) * inv;

        if (hit < 0.25 || hit > distance - 0.25) { continue; }
        let color = triangle.color_a.rgb * (1.0 - u - v)
                  + triangle.color_b.rgb * u + triangle.color_c.rgb * v;
        throughput *= clamp(color, float3(0.0), float3(1.0));
        if (all(throughput < float3(0.001))) { return float3(0.0); }
    }
    return throughput;
}
float sample_local_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
    if (!ENABLE_LOCAL_SHADOWS || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5) {
        return 1.0;
    }
    let from_light = world_position - light.position_radius.xyz;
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
    let direction = from_light / radial_distance;
    let to_light = -direction;
    let slope = 1.0 - max(dot(normalize(receiver_normal), to_light), 0.0);

    let biased_distance=max(major_distance-(0.5+1.0*slope),LOCAL_SHADOW_NEAR);
    let depth_ref = far_plane / (far_plane - LOCAL_SHADOW_NEAR)
        - (far_plane * LOCAL_SHADOW_NEAR) / ((far_plane - LOCAL_SHADOW_NEAR) * biased_distance);
    let helper = select(abs(direction.y) < 0.9, float3(0.0, 1.0, 0.0), float3(1.0, 0.0, 0.0));
    let tangent = normalize(cross(direction, helper));
    let bitangent = normalize(cross(direction, tangent));
    let spread = 1.6 / float(max(lighting_settings.local_shadows.z, 1u));
    let shadow_index = uint(light.shadow.x - 1.0);
    var visibility = 0.0;
    visibility += local_shadow_texture.SampleCmpLevelZero(local_shadow_sampler, float4(direction + tangent * spread + bitangent * spread, float(shadow_index)), depth_ref);
    visibility += local_shadow_texture.SampleCmpLevelZero(local_shadow_sampler, float4(direction - tangent * spread + bitangent * spread, float(shadow_index)), depth_ref);
    visibility += local_shadow_texture.SampleCmpLevelZero(local_shadow_sampler, float4(direction + tangent * spread - bitangent * spread, float(shadow_index)), depth_ref);
    visibility += local_shadow_texture.SampleCmpLevelZero(local_shadow_sampler, float4(direction - tangent * spread - bitangent * spread, float(shadow_index)), depth_ref);
    return visibility * 0.25;
}
bool baked_local_moving_maybe(PointLight light, float3 position) {
    if (!ENABLE_LOCAL_SHADOWS || (lighting_settings.baked_sun_debug_mode.w & 1u) == 0u || light.shadow.x < 0.5) { return false; }
    if (light.shape.x < 0.0) {
        let d=position-light.position_radius.xyz; let a=abs(d);
        var face=select(d.x>=0.0, 0u, 1u);
        if (a.y>a.x && a.y>=a.z) { face=select(d.y>=0.0, 2u, 3u); }
        if (a.z>a.x && a.z>a.y) { face=select(d.z>=0.0, 4u, 5u); }
        let packed = uint(-light.shape.x - 1.0);
        if ((packed & (1u << face)) == 0u) { return false; }

        let octants = (packed >> 6u) & 255u;
        if (octants != 0u) {
            let octant = select(d.x >= 0.0, 1u, 0u)
                | select(d.y >= 0.0, 2u, 0u)
                | select(d.z >= 0.0, 4u, 0u);
            if ((octants & (1u << octant)) == 0u) { return false; }
        }
    }
    return true;
}
float baked_local_moving_visibility(PointLight light, float3 position, float3 normal) {
    if (!baked_local_moving_maybe(light,position)) { return 1.0; }
    var moving=light;
    let cubes=djkLayers(local_shadow_texture);
    if (cubes < 16u) { return 1.0; }
    moving.shadow.x += 8.0;
    return sample_local_shadow_visibility(moving,position,normal);
}
float q3map_effective_distance(PointLight light, float distance_to_light) {
    let extra_distance = max(light.shadow.z, 0.0);
    return max(16.0, sqrt(distance_to_light * distance_to_light + extra_distance * extra_distance));
}
float q3map_surface_angle(PointLight light, float ndotl) {
    if (light.shadow.y <= 0.5) {
        return ndotl;
    }

    if (light.emitter.w > -1.5) {
        return 1.0;
    }
    var angle = ndotl;
    if (light.emitter.w < -2.0001) {
        let angle_scale = max(-light.emitter.w - 2.0, 1.0e-5);
        angle = min(angle / angle_scale, 1.0);
    }
    return max(angle, 0.0);
}
float local_light_attenuation(PointLight light, float distance_to_light) {

    let radius = max(light.position_radius.w, 1.0);
    if (light.shadow.y < 0.0) {
        
        let ratio = distance_to_light / radius;
        return pow(max(1.0 - ratio * ratio, 0.0), -light.shadow.y);
    }
    if (light.shadow.w >= 0.5 && !ENABLE_CLUSTERED_LITE_DLIGHTS) {

        let x = distance_to_light / radius;
        if (lighting_settings.map_minlight.w > 0.5) {

            let x2 = x * x;
            let window = clamp(1.0 - x2 * x2, 0.0, 1.0);
            return window * window * (0.25 / (0.25 + x2)) * 2.04;
        }
        return max(1.0 - x * x, 0.0);
    }
    let edge = max(1.0 - distance_to_light / radius, 0.0);
    return edge * edge;
}
float q3map_light_scalar(PointLight light, float distance_to_light, float surface_angle) {

    let intensity = light.color_intensity.a;
    let distance = q3map_effective_distance(light, distance_to_light);
    if (light.shadow.y > 1.5) {

        return max(intensity * surface_angle / (distance * distance), 0.0);
    }
    if (light.shadow.y > 0.5) {

        let radius = max(light.position_radius.w, 1.0);
        return intensity * (1.0 / 8000.0) * max(surface_angle - distance / radius, 0.0);
    }
    return 0.0;
}
bool q3map_fast_contribution_visible(float light_scalar) {

    return light_scalar > (1.0 / 255.0);
}
float local_light_surface_scale(PointLight light) {
    if (light.shadow.y < 0.0) {
        return 0.318309886; 
    }
    if (ENABLE_MAP_LIGHT_SIMULATION && light.shadow.y > 0.5) {
        return 1.0;
    }
    if (ENABLE_CLUSTERED_LITE_DLIGHTS && light.shadow.w >= 0.5) {
        return 2.20;
    }
    return 0.35;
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
ClusterRecord cluster_for_fragment(VertexOut input) {
    let width = max(lighting_settings.values.z, 1u);
    let height = max(lighting_settings.values.w, 1u);
    let tile_x = min(uint(input.clip_position.x / float(width) * float(CLUSTER_X)), CLUSTER_X - 1u);
    let tile_y = min(uint(input.clip_position.y / float(height) * float(CLUSTER_Y)), CLUSTER_Y - 1u);
    let depth = max(distance(camera.camera_pos_time.xyz, input.world_position), CLUSTER_NEAR);
    let z_fraction = clamp(
        log(depth / CLUSTER_NEAR) / log(CLUSTER_FAR / CLUSTER_NEAR),
        0.0,
        0.999999
    );
    let slice = min(uint(z_fraction * float(CLUSTER_Z)), CLUSTER_Z - 1u);
    let cluster_index = slice * CLUSTER_X * CLUSTER_Y + tile_y * CLUSTER_X + tile_x;
    return light_clusters[cluster_index];
}

#include "rt_core_glass.slang"
// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
float local_light_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
if (ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5) { return ray_traced_local_shadow_visibility(light, world_position, receiver_normal); }
    let stationary=sample_local_shadow_visibility(light,world_position,receiver_normal);
    if ((lighting_settings.baked_sun_debug_mode.w & 1u) == 0u) { return stationary; }
    return min(stationary,baked_local_moving_visibility(light,world_position,receiver_normal));
}
float3 local_light_shadow_rgb(PointLight light, float3 world_position, float3 receiver_normal) {
if (ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5) { return rt_local_shadow_rgb(light, world_position, receiver_normal); }
    let opaque_visibility = local_light_shadow_visibility(light, world_position, receiver_normal);
    if (opaque_visibility <= 0.0) { return float3(0.0); }
    let transmission = raster_glass_throughput(light, world_position);
    if ((lighting_settings.feature_flags.z & 0x400u) != 0u) {
        return select(any(transmission < float3(0.995)), float3(1.0, 0.05, 0.8), float3(1.0)) * opaque_visibility;
    }
    if ((lighting_settings.feature_flags.z & 0x800u) != 0u) {
        return (float3(1.0) - transmission) * opaque_visibility;
    }
    return float3(opaque_visibility) * transmission;
}

#include "rt_receiver_shared.slang"
#include "rt_model_color.slang"
