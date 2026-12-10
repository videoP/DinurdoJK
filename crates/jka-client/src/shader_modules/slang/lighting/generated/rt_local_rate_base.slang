// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
struct Camera {
    column_major float4x4 view_proj;
    float4 camera_pos_time;
    float4 clip_plane;
    uint4 render_flags;
    float4 camera_forward;
    column_major float4x4 unjittered_view_proj;
    column_major float4x4 previous_unjittered_view_proj;
    float4 jump_shade;
    float4 foliage_wind;
};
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
    uint indices[64];
};
struct VertexOut {
    float4 clip_position;
    float3 world_position;
};
static const uint CLUSTER_X = 16u;
static const uint CLUSTER_Y = 9u;
static const uint CLUSTER_Z = 24u;
static const float CLUSTER_NEAR = 1.0;
static const float CLUSTER_FAR = 65536.0;
static const bool ENABLE_LOCAL_SHADOWS =true;
static const uint MATERIAL_FLAG_ALPHA_VERTEX =0x00100000u;
static const uint MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX =0x00200000u;

struct RtLocalRateSettings {
    column_major float4x4 inverse_view_proj;
    uint4 dimensions;
    uint4 flags;
    float4 prev_camera_pos;
};

float3 rt_shadow_world_position(float2 pixel, float depth) {
    let uv = pixel / float2(rt_shadow_settings.dimensions.xy);
    let h = mul(rt_shadow_settings.inverse_view_proj, float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.5, 1.0));
    let direction = normalize(h.xyz / h.w - camera.camera_pos_time.xyz);
    return camera.camera_pos_time.xyz + direction * depth;
}

uint rt_rate_pack_surface(float depth, float3 normal) {
    var oct = normal.xy / (abs(normal.x) + abs(normal.y) + abs(normal.z));
    if (normal.z < 0.0) { oct = (1.0 - abs(oct.yx)) * select(oct >= float2(0.0), float2(1.0), float2(-1.0)); }
    return (pack2x16float(float2(depth, 0.0)) & 65535u)
        | ((pack4x8snorm(float4(oct, 0.0, 0.0)) & 65535u) << 16u);
}

float rt_rate_depth(uint surface) {
    return unpack2x16float(surface & 65535u).x;
}

float3 rt_rate_normal(uint surface) {
    let oct = unpack4x8snorm(surface >> 16u).xy;
    var normal = float3(oct, 1.0 - abs(oct.x) - abs(oct.y));
    if (normal.z < 0.0) { normal = float3((1.0 - abs(normal.yx)) * select(normal.xy >= float2(0.0), float2(1.0), float2(-1.0)), normal.z); }
    return normalize(normal);
}
[[vk::binding(0,0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0,1)]] ConstantBuffer<RtLocalRateSettings> rt_shadow_settings : register(b0, space1);
[[vk::binding(1,1)]] Texture2D<float4> rt_full_depth : register(t1, space1);
[[vk::binding(2,1)]] Texture2D<float4> rt_motion_vectors : register(t2, space1);
[[vk::binding(3,1)]] Texture2DArray<uint4> rt_local_prev : register(t3, space1);
[[vk::binding(4,1)]] [[vk::image_format("rgba32ui")]] RWTexture2DArray<uint4> rt_local_out : register(u4, space1);
[[vk::binding(5,1)]] ConstantBuffer<LightingSettings> lighting_settings : register(b5, space1);
[[vk::binding(6,1)]] StructuredBuffer<PointLight> dynamic_lights : register(t6, space1);
[[vk::binding(7,1)]] StructuredBuffer<ClusterRecord> light_clusters : register(t7, space1);
[[vk::binding(8,1)]] [[vk::image_format("rgba32ui")]] RWTexture2DArray<uint4> rt_local_published : register(u8, space1);

void rt_local_store(int2 pixel, uint4 masks, uint4 metadata) {
    let record = uint4(metadata.xyz, masks.x);
    rt_local_out[int3(pixel, 0)] = record;
    rt_local_published[int3(pixel, 0)] = record;
    if (rt_sample_count() > 1u) {
        rt_local_out[int3(pixel, 1)] = masks;
        rt_local_published[int3(pixel, 1)] = masks;
    }
}

float3 rt_local_point(int2 pixel) {
    let p = clamp(pixel, int2(0), int2(rt_shadow_settings.dimensions.xy) - 1);
    return rt_shadow_world_position(float2(p) + 0.5, rt_full_depth.Load(int3(p, 0)).x);
}

uint rt_light_hash(uint hash, PointLight light, uint index) {
    var h = (hash ^ index) * 16777619u;
    uint4 words[5] = {asuint(light.position_radius), asuint(light.color_intensity), asuint(light.emitter), asuint(light.shape), asuint(light.shadow)};
    for (uint i = 0u; i < 5u; i += 1u) {
        h = (h ^ words[i].x) * 16777619u;
        h = (h ^ words[i].y) * 16777619u;
        h = (h ^ words[i].z) * 16777619u;
        h = (h ^ words[i].w) * 16777619u;
    }
    return h;
}

[shader("compute")] [numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= rt_shadow_settings.dimensions.xy)) { return; }
    let pixel = int2(id.xy);
    let depth = rt_full_depth.Load(int3(pixel, 0)).x;
    if (!(depth > 0.0 && depth < 65000.0)) {
        rt_local_store(pixel, uint4(0u), uint4(0u)); return;
    }
    let position = rt_local_point(pixel);
    let left = position - rt_local_point(pixel - int2(1, 0));
    let right = rt_local_point(pixel + int2(1, 0)) - position;
    let up = position - rt_local_point(pixel - int2(0, 1));
    let down = rt_local_point(pixel + int2(0, 1)) - position;

    let dx = select(dot(left, left) > 1e-10
        && (dot(right, right) <= 1e-10 || dot(left, left) < dot(right, right)), left, right);
    let dy = select(dot(up, up) > 1e-10
        && (dot(down, down) <= 1e-10 || dot(up, up) < dot(down, down)), up, down);
    let cross_normal = cross(dx, dy);
    if (dot(cross_normal, cross_normal) <= 1e-12) {
        
        rt_local_store(pixel, uint4(0u), uint4(0u)); return;
    }
    var normal = normalize(cross_normal);
    normal *= select(dot(normal, camera.camera_pos_time.xyz - position) >= 0.0, 1.0, -1.0);
    VertexOut input = (VertexOut)0;
    input.clip_position = float4(float2(pixel) + 0.5, 0.0, 1.0);
    input.world_position = position;
    let cluster = cluster_for_fragment(input);
    if (cluster.count == 0u) { rt_local_store(pixel, uint4(0u), uint4(0u)); return; }
    var signature = uint(rt_sample_count()) + 8u * rt_shadow_settings.flags.z;
    for (uint i = 0u; i < min(cluster.count, 64u); i += 1u) {
        signature = rt_light_hash(signature, dynamic_lights[cluster.indices[i]], cluster.indices[i]);
    }
    let rate = max(rt_shadow_settings.dimensions.w, 1u);
    let phase = rt_shadow_settings.dimensions.z % rate;
    let cell = (id.x & 1u) + 2u * (id.y & 1u);
    let scheduled = select(rate == 4u, cell == phase, (id.x + id.y) % 2u == phase);
    var trace = scheduled || rt_shadow_settings.flags.y == 0u;
    let uv = (float2(pixel) + 0.5) / float2(rt_shadow_settings.dimensions.xy)
        - rt_motion_vectors.Load(int3(pixel, 0)).xy;
    var old_masks = uint4(0u);
    var old_meta = uint4(0u);
    if (!trace && all(uv >= float2(0.0)) && all(uv < float2(1.0))) {
        let p = int2(uv * float2(rt_shadow_settings.dimensions.xy));
        old_meta = rt_local_prev.Load(int4(p, 0, 0));
        old_masks = uint4(old_meta.w, 0u, 0u, 0u);
        if (rt_sample_count() > 1u) { old_masks = rt_local_prev.Load(int4(p, 1, 0)); }
        let expected = distance(rt_shadow_settings.prev_camera_pos.xyz, position);
        trace = old_meta.x == 0u || old_meta.y != signature
            || abs(rt_rate_depth(old_meta.x) - expected) > max(depth * 0.001, 0.05)
            || dot(normal, rt_rate_normal(old_meta.x)) < 0.9995;

        int2 offsets[4] = {int2(1, 0), int2(-1, 0), int2(0, 1), int2(0, -1)};
        for (uint j = 0u; j < 4u && !trace; j += 1u) {
            let q = clamp(p + offsets[j], int2(0), int2(rt_shadow_settings.dimensions.xy) - 1);
            let neighbour = rt_local_prev.Load(int4(q, 0, 0));
            var neighbour_masks = uint4(neighbour.w, 0u, 0u, 0u);
            if (rt_sample_count() > 1u) { neighbour_masks = rt_local_prev.Load(int4(q, 1, 0)); }
            if (neighbour.y == signature && any(neighbour_masks != old_masks)) { trace = true; }
        }
    } else { trace = true; }
    var masks = old_masks;
    var seed = old_meta.z;
    if (trace) {
        seed = rt_emitter_seed(input);
        masks = uint4(0u);
        for (uint i = 0u; i < min(cluster.count, 64u); i += 1u) {
            let light = dynamic_lights[cluster.indices[i]];

            if (light.shadow.w < 0.5) { continue; }
            let count = rt_local_sample_count(light);
            for (uint s = 0u; s < count; s += 1u) {
                let sampled = rt_sample_local_emitter_seed(light, input, cluster.indices[i], s, count, seed);
                let visibility = ray_traced_local_shadow_visibility(sampled, position, normal);
                if (visibility > 0.5) { masks[s] |= 1u << i; }
            }
        }
    }
    rt_local_store(pixel, masks, uint4(rt_rate_pack_surface(depth, normal), signature, seed, 0u));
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
