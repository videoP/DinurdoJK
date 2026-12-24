// sky_bake. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

[[vk::binding(0, 0)]] Texture2D<float4> sky_rt : register(t0, space0);

[[vk::binding(1, 0)]] Texture2D<float4> sky_bk : register(t1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> sky_lf : register(t2, space0);

[[vk::binding(3, 0)]] Texture2D<float4> sky_ft : register(t3, space0);

[[vk::binding(4, 0)]] Texture2D<float4> sky_up : register(t4, space0);

[[vk::binding(5, 0)]] Texture2D<float4> sky_dn : register(t5, space0);

[[vk::binding(6, 0)]] SamplerState sky_sampler : register(s6, space0);

static const float PI = 3.141592653589793;

static const uint2 SKY_SIZE = uint2(512u, 256u);

float2 face_uv(float s, float t);

float3 sample_faces(float3 direction, float lod);


[shader("vertex")]
float4 vs(uint i : SV_VulkanVertexID) : SV_Position {
let p = float2(float((i << 1u) & 2u), float(i & 2u));
    return float4(p * 2.0 - 1.0, 0.0, 1.0);
}


float2 face_uv(float s, float t) {
return clamp(float2((s + 1.0) * 0.5, (1.0 - t) * 0.5), float2(0.001), float2(0.999));
}


float3 sample_faces(float3 direction, float lod) {
let d = normalize(float3(direction.x, -direction.z, direction.y));
    let a = abs(d);
    if ((a.x >= a.y && a.x >= a.z)) {
        if ((d.x >= 0.0)) { return textureSampleLevel(sky_rt, sky_sampler, face_uv(-d.y / a.x, d.z / a.x), lod).rgb; }
        return textureSampleLevel(sky_lf, sky_sampler, face_uv(d.y / a.x, d.z / a.x), lod).rgb;
    }
    if ((a.y >= a.z)) {
        if ((d.y >= 0.0)) { return textureSampleLevel(sky_bk, sky_sampler, face_uv(d.x / a.y, d.z / a.y), lod).rgb; }
        return textureSampleLevel(sky_ft, sky_sampler, face_uv(-d.x / a.y, d.z / a.y), lod).rgb;
    }
    if ((d.z >= 0.0)) { return textureSampleLevel(sky_up, sky_sampler, face_uv(-d.y / a.z, -d.x / a.z), lod).rgb; }
    return textureSampleLevel(sky_dn, sky_sampler, face_uv(-d.y / a.z, d.x / a.z), lod).rgb;
}


[shader("fragment")]
float4 fs(float4 pixel : SV_Position) : SV_Target0 {
let uv = pixel.xy / float2(SKY_SIZE);
    
    let phi = (uv.x - 0.5) * 2.0 * PI;
    let theta = uv.y * PI;
    let d = float3(sin(theta) * cos(phi), cos(theta), sin(theta) * sin(phi));
    
    return float4(max(sample_faces(d, 2.0), float3(0.0)), 1.0);
}
