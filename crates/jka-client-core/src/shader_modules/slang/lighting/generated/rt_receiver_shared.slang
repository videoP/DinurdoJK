// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
struct RtShadowReceiverFlags {
    uint4 flags;
};
[[vk::binding(15,3)]] ConstantBuffer<RtShadowReceiverFlags> rt_shadow_flags : register(b15, space3);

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

[[vk::binding(17,3)]] Texture2DArray<uint4> rt_local_rate_cache : register(t17, space3);

uint4 rt_rate_metadata(VertexOut input) {
    if (rt_shadow_flags.flags.y == 0u || camera.render_flags.x != 0u) { return uint4(0u); }
    let dims = int2(djkDims(rt_local_rate_cache));
    let pixel = int2(input.clip_position.xy);
    if (any(pixel < int2(0)) || any(pixel >= dims)) { return uint4(0u); }
    let record = rt_local_rate_cache.Load(int4(pixel, 0, 0));
    let depth = distance(input.world_position, camera.camera_pos_time.xyz);
    if (record.x == 0u || abs(rt_rate_depth(record.x) - depth) > max(depth * 0.001, 0.05)) {
        return uint4(0u);
    }
    let slice = min(uint(clamp(log(max(depth, 1.0)) / log(65536.0), 0.0, 0.999999) * 24.0), 23u);
    let cached_slice = min(uint(clamp(log(max(rt_rate_depth(record.x), 1.0)) / log(65536.0), 0.0, 0.999999) * 24.0), 23u);
    if (slice != cached_slice) { return uint4(0u); }
    return record;
}

uint rt_rate_emitter_seed(VertexOut input) {
    let record = rt_rate_metadata(input);
    if (record.x != 0u) { return record.z; }
    return rt_emitter_seed(input);
}

float rt_rate_local_visibility(VertexOut input, float3 normal, uint slot, uint sample_index) {
    let record = rt_rate_metadata(input);
    if (record.x == 0u || slot >= 32u || sample_index >= 4u) { return -1.0; }
    if (dot(normalize(normal), rt_rate_normal(record.x)) < 0.9995) { return -1.0; }
    if (sample_index == 0u) { return float((record.w >> slot) & 1u); }
    let masks = rt_local_rate_cache.Load(int4(int2(input.clip_position.xy), 1, 0));
    return float((masks[sample_index] >> slot) & 1u);
}

struct RtRisReservoir {
    PointLight light;
    float3 contribution;
    float3 specular;
    float weight_sum;
    float selected_target_function;
    uint count;
};

uint rt_ray_rate() {
    return clamp(rt_shadow_flags.flags.w, 1u, 4u);
}

void rt_ris_update(inout RtRisReservoir reservoir, PointLight light, float3 contribution, float3 specular, inout uint rng) {
    reservoir.count += 1u;
    if (all(contribution == float3(0.0)) && all(specular == float3(0.0))) { return; }
    if (reservoir.weight_sum == 0.0) {

        reservoir.selected_target_function = 1.0;
        reservoir.weight_sum = -1.0;
        reservoir.light = light;
        reservoir.contribution = contribution;
        reservoir.specular = specular;
        return;
    }
    if (reservoir.weight_sum < 0.0) {
        let first_target = dot(abs(reservoir.contribution) + abs(reservoir.specular), float3(0.2126, 0.7152, 0.0722));
        reservoir.weight_sum = first_target;
        reservoir.selected_target_function = first_target;
    }

    let target_function = dot(abs(contribution) + abs(specular), float3(0.2126, 0.7152, 0.0722));
    if (target_function <= 0.0) { return; }
    let resampling_weight = target_function;
    reservoir.weight_sum += resampling_weight;
    if (rt_rand_f(rng) * reservoir.weight_sum < resampling_weight) {
        reservoir.selected_target_function = target_function;
        reservoir.light = light;
        reservoir.contribution = contribution;
        reservoir.specular = specular;
    }
}

float rt_ris_unbiased_weight(RtRisReservoir reservoir) {
    if (reservoir.selected_target_function <= 0.0) { return 0.0; }
    if (reservoir.weight_sum < 0.0) { return 1.0; }
    return reservoir.weight_sum / reservoir.selected_target_function;
}

float3 rt_ris_candidate_shadow_rgb(PointLight light, float3 position, float3 normal) {
    
    if (ENABLE_RAY_TRACED_SHADOWS && light.shadow.w >= 0.5) { return float3(1.0); }
    return local_light_shadow_rgb(light, position, normal);
}
float3 rt_rate_local_shadow_rgb(PointLight light, VertexOut input, float3 normal, uint slot, uint sample_index) {if (light.shadow.w<0.5){return local_light_shadow_rgb(light,input.world_position,normal);}return rt_local_shadow_rgb(light,input.world_position,normal);}
