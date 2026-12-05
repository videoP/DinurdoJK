// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
#include "generated_abi.slang"
#include "sky_environment.slang"
#include "sky_gain.slang"
struct SkyVertex {
    uint gpu_index;
    uint packed;
    uint2 reserved;
    float4 authored_color;
};
struct Settings {
    float4 moon;
    uint4 flags;
    float4 gain;
};
[[vk::binding(0,0)]] StructuredBuffer<SkyVertex> receivers : register(t0, space0);
[[vk::binding(1,0)]] RWStructuredBuffer<uint> world_vertex_words : register(u1, space0);
[[vk::binding(2,0)]] Texture2D<float4> sky_atlas : register(t2, space0);
[[vk::binding(3,0)]] SamplerState sky_atlas_sampler : register(s3, space0);
[[vk::binding(4,0)]] ConstantBuffer<SkyEnvironment> sky_environment : register(b4, space0);
[[vk::binding(5,0)]] ConstantBuffer<Settings> settings : register(b5, space0);

float3 sky_octahedral_decode(float2 e) {
    var n = float3(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(n.x >= 0.0, -t, t);
    n.y += select(n.y >= 0.0, -t, t);
    return normalize(n);
}

float3 vertex_sky_gain(uint packed, float2 transport) {
    if (settings.flags.x == 0u || (packed & 0x80000000u) == 0u) { return float3(1.0); }
    let e = float2(float((packed >> 11u) & 1023u), float((packed >> 21u) & 1023u)) / 1023.0 * 2.0 - 1.0;
    let n = sky_octahedral_decode(e);
    let ambient_visibility = float(packed & 63u) / 63.0;
    if ((settings.flags.w & 1u) != 0u) {
        return vanilla_sky_gain(n, settings.moon.xyz, ambient_visibility,
            clamp(asfloat(settings.flags.z), 0.0, 1.0),
            (settings.flags.w & 2u) != 0u, settings.gain);
    }
    let direct_visibility = float((packed >> 6u) & 31u) / 31.0;
    let ambient = env_irradiance(sky_atlas, sky_atlas_sampler, sky_environment, n) / 3.14159265 * ambient_visibility;
    let moon_active = settings.flags.y != 0u;
    let direction = select(moon_active, settings.moon.xyz, sky_environment.light_direction);
    let color = select(moon_active, float3(0.70, 0.82, 1.0), sky_environment.light_color);
    let intensity = select(moon_active, settings.moon.w, sky_environment.light_intensity);
    let direct = color * intensity * max(dot(n, direction), 0.0) * direct_visibility;
    let full_gain = sky_gain_calibrated(clamp(ambient * 0.5 + direct * 0.2, float3(0.03), float3(4.0)),
        float3(1.0), select(moon_active, -1.0, direction.y), settings.gain);
    let isolation = (settings.flags.w & 2u) != 0u;
    var weight = 1.0;
    if (isolation) {
        let response = select(all(transport >= float2(0.0)), transport, float2(ambient_visibility, 0.0));
        weight = sky_transport_daylight_share(response);
    }
    return lerp(float3(1.0), full_gain,
        clamp(asfloat(settings.flags.z), 0.0, 1.0) * weight);
}
[shader("compute")] [numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    let index = id.x + (settings.flags.w >> 2u);
    if (index >= djkCount(receivers)) { return; }
    let receiver = receivers[index];
    let gain = vertex_sky_gain(receiver.packed, asfloat(receiver.reserved));
    let offset = receiver.gpu_index * 15u + 10u;
    world_vertex_words[offset] = asuint(receiver.authored_color.x * gain.x);
    world_vertex_words[offset + 1u] = asuint(receiver.authored_color.y * gain.y);
    world_vertex_words[offset + 2u] = asuint(receiver.authored_color.z * gain.z);
}
