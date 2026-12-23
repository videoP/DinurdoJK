// WP04 source candidate, offline assembled before translation.
// Extracted Rust raw string SHADER
#include "../translated/wp04_compat.slang"

struct Params {
    float4 map_scales[3];
    float4 ocean_info;
    float4 swell;
    float4 swell_motion;
    float4 eye;
};
[[vk::binding(0, 0)]] Texture2DArray<float4> displacement : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState wave_sampler : register(s1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<Params> params : register(b2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<float4> result : register(u3, space0);



float3 displacement_m(float2 world_m) {
    var d = float3(0.0);
    var crest_scale = 1.0;
    if (params.map_scales[0].z > 0.0) {
    for (var i = 0u; i < 3u; i = i + 1u) {
        let scale = params.map_scales[i];
        let uv = world_m * float2(1.0, -1.0) * scale.xy;
        let wp_sample_value = wp_sample_level(displacement, wave_sampler, uv, int(i), 0.0);
        if (wp_sample_value.w < 0.0) { crest_scale = -wp_sample_value.w; }
        d += wp_sample_value.xyz
            * float3(1.0, 1.0, -1.0) * scale.z;
    }
    }
    d.x *= params.swell_motion.z;
    d.z *= params.swell_motion.z;
    let phase = dot(world_m, params.swell.xy) * params.swell.z - params.swell_motion.x * params.swell_motion.w;
    let horizontal = params.swell.w * params.swell_motion.y * cos(phase) * crest_scale;
    d += float3(params.swell.x * horizontal, params.swell.w * sin(phase), params.swell.y * horizontal);
    return d;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main() {
    let units_per_metre = max(params.ocean_info.z, 0.001);
    let target_m = params.eye.xy / units_per_metre;
    
    
    var q = target_m;
    var d = displacement_m(q);
    for (var i = 0u; i < 12u; i = i + 1u) {
        q = q + 0.6 * ((target_m - d.xz) - q);
        d = displacement_m(q);
    }
    let residual_m = length(q + d.xz - target_m);
    
    
    var naive_m = 0.0;
    if (params.map_scales[0].z > 0.0) {
    for (var i = 0u; i < 2u; i = i + 1u) {
        let scale = params.map_scales[i];
        let uv = target_m * float2(1.0, -1.0) * scale.xy;
        naive_m += wp_sample_level(displacement, wave_sampler, uv, int(i), 0.0).y * scale.z;
    }
    }
    let phase = dot(target_m, params.swell.xy) * params.swell.z - params.swell_motion.x * params.swell_motion.w;
    naive_m += params.swell.w * sin(phase);
    result[0] = float4(d.y * units_per_metre, residual_m * units_per_metre, 1.0, naive_m * units_per_metre);
}


