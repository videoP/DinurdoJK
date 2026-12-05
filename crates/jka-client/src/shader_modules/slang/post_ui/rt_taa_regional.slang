// Source: rt_taa.wgsl and expanded BSP PointLight/ClusterRecord/LightingSettings.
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
    float4 baked_sun_direction_strength;
    float4 baked_sun_radiance;
    float4x4 original_sun_shadow_view_proj;
    float4 original_sun_shadow_params;
    float4 baked_indirect_adjust;
    float4 baked_indirect_curve;
    uint4 baked_sun_debug_mode;
    float4 runtime_sun_direction;
    float4 runtime_sun_radiance;
};

[[vk::binding(0, 1)]] StructuredBuffer<PointLight> rt_taa_lights : register(t0, space1);
[[vk::binding(1, 1)]] StructuredBuffer<ClusterRecord> rt_taa_clusters : register(t1, space1);
[[vk::binding(2, 1)]] ConstantBuffer<LightingSettings> rt_taa_lighting : register(b2, space1);

bool rt_taa_mask(float2 uv, float depth) {
    if (!valid_depth(depth) || rt_taa_lighting.values.y == 0u) { return false; }
    let world = world_position(uv, depth);
    let tile = min(uint2(uv * float2(16.0, 9.0)), uint2(15u, 8u));
    let slice = min(uint(clamp(log(max(depth, 1.0)) / log(65536.0), 0.0, 0.999999) * 24.0), 23u);
    let cluster_index = slice * 144u + tile.y * 16u + tile.x;
    for (var i = 0u; i < min(rt_taa_clusters[cluster_index].count, 32u); i += 1u) {
        let index = rt_taa_clusters[cluster_index].indices[i];
        if (index >= rt_taa_lighting.values.y) { continue; }
        let light = rt_taa_lights[index];
        if (light.shadow.w < 0.5 || light.color_intensity.a <= 0.0
            || max(max(light.color_intensity.r, light.color_intensity.g), light.color_intensity.b) <= 0.0) { continue; }
        let delta = world - light.position_radius.xyz;
        let radius = light.position_radius.w + max(light.shadow.z, 0.0)
            + select(light.emitter.w < -0.5, length(light.emitter.xyz), 0.0);
        if (light.position_radius.w <= 0.0 || dot(delta, delta) >= radius * radius) { continue; }
        if (light.emitter.w > 2.5 && dot(delta, delta) > 1e-8) {
            if (dot(normalize(light.emitter.xyz), normalize(delta)) <= light.shape.y) { continue; }
        }
        return true;
    }
    return false;
}

float rt_taa_pack_depth(float depth) {
    return clamp(log2(max(depth, 1.0)) / 20.0 + 0.02, 0.02, 1.0);
}

TaaResolve rt_taa_resolve(float2 uv) {
    let dims = djk_dimensions(scene_texture);
    let pixel = taa_pixel_from_uv(uv, dims);
    var current = djk_load(scene_texture, pixel, 0).rgb;
    if (settings.taa_params.x > 0.5) { current = taa_tonemap(current); }
    let depth = depth_at_pixel(pixel);
    if (!rt_taa_mask(uv, depth)) { return TaaResolve(current, 0.0); }
    let packed_depth = rt_taa_pack_depth(depth);
    if (settings.scene.w <= 0.5) { return TaaResolve(current, packed_depth); }

    let motion = taa_motion_nearest(uv);
    let history_uv = uv - motion;
    if (any(history_uv < float2(0.0)) || any(history_uv > float2(1.0))) {
        return TaaResolve(current, packed_depth);
    }
    let previous_depth = djk_load(history_texture, taa_pixel_from_uv(history_uv, dims), 0).a;
    let world = world_position(uv, depth);
    let expected_depth = rt_taa_pack_depth(distance(world, settings.prev_camera_pos_time.xyz));
    
    if (previous_depth <= 0.0 || abs(previous_depth - expected_depth) > 0.008) {
        return TaaResolve(current, packed_depth);
    }

    let texel = 1.0 / float2(dims);
    var sum = float3(0.0);
    var square_sum = float3(0.0);
    for (var y = -1; y <= 1; y += 1) {
        for (var x = -1; x <= 1; x += 1) {
            let djk_sample = taa_sample_current_nearest(uv + float2(float(x), float(y)) * texel);
            sum += djk_sample;
            square_sum += djk_sample * djk_sample;
        }
    }
    let mean = sum / 9.0;
    let sigma = sqrt(max(square_sum / 9.0 - mean * mean, float3(0.0)));
    let history = history_texture.SampleLevel(scene_sampler, history_uv, 0.0).rgb;
    let clipped = taa_ycocg_to_rgb(taa_clip_towards_aabb_center(
        taa_rgb_to_ycocg(history), taa_rgb_to_ycocg(current), mean - sigma, mean + sigma));
    let moving = length(motion * float2(dims));
    let weight = lerp(0.1, 0.25, clamp(moving / 8.0, 0.0, 1.0));
    return TaaResolve(lerp(clipped, current, weight), packed_depth);
}
