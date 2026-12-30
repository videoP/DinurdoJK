// cubemap_filter. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct FilterParams {
    float4 size_face_roughness_luma;
};

[[vk::binding(0, 0)]] TextureCube<float4> environment : register(t0, space0);

[[vk::binding(1, 0)]] SamplerState environment_sampler : register(s1, space0);

[[vk::binding(2, 0)]] ConstantBuffer<FilterParams> params : register(b2, space0);

float3 cube_direction(uint face, float2 p);

float2 hammersley(uint i, uint count);

float3 importance_sample_ggx(float2 xi, float roughness, float3 n);


[shader("vertex")]
float4 vs_fullscreen(uint index : SV_VulkanVertexID) : SV_Position {
return float4(float((index << 1u) & 2u) * 2.0 - 1.0, float(index & 2u) * 2.0 - 1.0, 0.0, 1.0);
}


float3 cube_direction(uint face, float2 p) {
switch (face) {
        case 0u: { return normalize(float3(1.0, -p.y, -p.x)); }
        case 1u: { return normalize(float3(-1.0, -p.y, p.x)); }
        case 2u: { return normalize(float3(p.x, 1.0, p.y)); }
        case 3u: { return normalize(float3(p.x, -1.0, -p.y)); }
        case 4u: { return normalize(float3(p.x, -p.y, 1.0)); }
        default: { return normalize(float3(-p.x, -p.y, -1.0)); }
    }
}


float2 hammersley(uint i, uint count) {
return float2(float(i) / float(count), float(reversebits(i)) * 2.3283064365386963e-10);
}


float3 importance_sample_ggx(float2 xi, float roughness, float3 n) {
let a = roughness * roughness;
    let phi = 6.28318530718 * xi.x;
    let cos_theta = sqrt((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y));
    let sin_theta = sqrt(max(1.0 - cos_theta * cos_theta, 0.0));
    let h = float3(sin_theta * cos(phi), sin_theta * sin(phi), cos_theta);
    let up = djk_select(float3(1.0, 0.0, 0.0), float3(0.0, 0.0, 1.0), abs(n.z) < 0.999);
    let tangent = normalize(cross(up, n));
    return tangent * h.x + cross(n, tangent) * h.y + n * h.z;
}


[shader("fragment")]
float4 fs_prefilter(float4 position : SV_Position) : SV_Target0 {
let p = position.xy / params.size_face_roughness_luma.x * 2.0 - float2(1.0);
    let n = cube_direction(uint(params.size_face_roughness_luma.y), p);
    let roughness = params.size_face_roughness_luma.z;
    if ((roughness == 0.0)) {
        return float4(textureSampleLevel(environment, environment_sampler, n, 0.0).rgb, params.size_face_roughness_luma.w);
    }
    var color = float3(0.0);
    var weight = 0.0;
    let resolution = float(textureDimensions(environment).x);
    let sa_texel = 12.56637061436 / (6.0 * resolution * resolution);
    for (var i = 0u; i < 256u; i += 1u) {
        let h = importance_sample_ggx(hammersley(i, 256u), roughness, n);
        let l = 2.0 * dot(n, h) * h - n;
        let nl = clamp(dot(n, l), 0.0, 1.0);
        if ((nl > 0.0)) {
            let nh = max(dot(n, h), 0.0);
            let hv = max(dot(h, n), 0.0);
            let a2 = roughness * roughness;
            let d = (nh * a2 - nh) * nh + 1.0;
            let distribution = a2 / max(3.14159265359 * d * d, 1e-8);
            let pdf = distribution * nh / max(4.0 * hv, 1e-6) + 0.0001;
            let sa_sample = 1.0 / (256.0 * pdf + 0.0001);
            let mip = 0.5 * log2(sa_sample / sa_texel);
            color += textureSampleLevel(environment, environment_sampler, l, mip).rgb * nl;
            weight += nl;
        }
    }
    return float4(color / max(weight, 1e-6), params.size_face_roughness_luma.w);
}


[shader("fragment")]
float4 fs_downsample(float4 position : SV_Position) : SV_Target0 {
let size = params.size_face_roughness_luma.x;
    let face = uint(params.size_face_roughness_luma.y);
    var color = float3(0.0);
    for (var y = 0u; y < 2u; y += 1u) { for (var x = 0u; x < 2u; x += 1u) {
        let p = (position.xy + float2(float(x), float(y)) * 0.5 - float2(0.25)) / size * 2.0 - float2(1.0);
        color += textureSampleLevel(environment, environment_sampler, cube_direction(face, p), 0.0).rgb;
    }}
    return float4(color * 0.25, 1.0);
}


// Water cubemaps (renderer/reflections/water_cubemaps.rs): a capture's alpha is -1 where nothing was drawn.
// Out: color * coverage, coverage.
[shader("fragment")]
float4 fs_water_resolve(float4 position : SV_Position) : SV_Target0 {
let p = position.xy / params.size_face_roughness_luma.x * 2.0 - float2(1.0);
    let seen = textureSampleLevel(environment, environment_sampler, cube_direction(uint(params.size_face_roughness_luma.y), p), 0.0);
    let coverage = clamp(seen.a + 1.0, 0.0, 1.0);
    return float4(max(seen.rgb, float3(0.0)) * coverage, coverage);
}


[shader("fragment")]
float4 fs_water_downsample(float4 position : SV_Position) : SV_Target0 {
let size = params.size_face_roughness_luma.x;
    let face = uint(params.size_face_roughness_luma.y);
    var sum = float4(0.0);
    for (var y = 0u; y < 2u; y += 1u) { for (var x = 0u; x < 2u; x += 1u) {
        let p = (position.xy + float2(float(x), float(y)) * 0.5 - float2(0.25)) / size * 2.0 - float2(1.0);
        sum += textureSampleLevel(environment, environment_sampler, cube_direction(face, p), 0.0);
    }}
    return sum * 0.25;
}


[shader("fragment")]
float4 fs_brdf(float4 position : SV_Position) : SV_Target0 {
let roughness = position.x / 128.0;
    let nv = position.y / 128.0;
    let v = float3(sqrt(max(1.0 - nv * nv, 0.0)), 0.0, nv);
    var scale_bias = float2(0.0);
    let m = roughness * roughness;
    let m2 = m * m;
    for (var i = 0u; i < 1024u; i += 1u) {
        let xi = hammersley(i, 1024u);
        let phi = 6.28318530718 * xi.x;
        let cos_theta = sqrt((1.0 - xi.y) / (1.0 + (m2 - 1.0) * xi.y));
        let sin_theta = sqrt(max(1.0 - cos_theta * cos_theta, 0.0));
        let h = float3(sin_theta * cos(phi), sin_theta * sin(phi), cos_theta);
        let vh = max(dot(v, h), 0.0);
        let nl = max(2.0 * dot(v, h) * h.z - nv, 0.0);
        if ((nl > 0.0)) {
            let vis_v = nl * sqrt(nv * (nv - nv * m2) + m2);
            let vis_l = nv * sqrt(nl * (nl - nl * m2) + m2);
            let visibility = 0.5 / max(vis_v + vis_l, 1e-8);
            let weighted_pdf = nl * visibility * (4.0 * vh / max(h.z, 1e-6));
            let fresnel = pow(1.0 - vh, 5.0);
            scale_bias += float2(1.0 - fresnel, fresnel) * weighted_pdf;
        }
    }
    return float4(scale_bias / 1024.0, 0.0, 1.0);
}
