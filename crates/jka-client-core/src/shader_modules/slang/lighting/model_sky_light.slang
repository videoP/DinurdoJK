// The relit sky's light on models: the gain lightmap_compose gives the map's light, from the diffuse light of the same
// CubeUV atlas on six axes, then the relit sun (renderer/environment/model_sky_light.rs).
#include "full_compat.slang"
#include "djk_shared/interface__vanilla_sky_gain_b67afca62c8f.slang"

struct Params {
    float4 atlas;     // texel size, widest mip, toward-light y
    float4 direct;    // the sky's own sun or moon, strength
    float4 direction; // toward the light, isolation
    float4 sun;       // radiance of the relit sun or moon, 1 where it replaces the map's
    float4 gain;      // sky_gain_calibrated
    float4 open_sun;  // the relit sun where the map's own is unknown
};
[[vk::binding(0, 0)]] RWStructuredBuffer<float4> model_sky;
[[vk::binding(1, 0)]] ConstantBuffer<Params> params;
[[vk::binding(2, 0)]] Texture2D<float4> atlas;
[[vk::binding(3, 0)]] SamplerState atlas_sampler;

// environment.wgsl cube_uv_texel at roughness 1 (the atlas's most blurred level, mip -2: 16 px faces), along an axis:
// the middle of its face.
float2 diffuse_texel(uint face) {
    float2 uv = float2(8.0 + float(face % 3) * 16.0, 8.0 + float(face / 3) * 16.0);
    uv.x += 6.0 * 3.0 * 16.0;
    uv.y += 4.0 * (exp2(params.atlas.z) - 16.0);
    return uv;
}

// As lightmap_compose_generated.slang.
float3 map_gain(float3 light) {
    return sky_gain_calibrated(clamp(light, float3(params.gain.w > 0.5 ? 0.0 : 0.03), float3(4.0)), float3(1.0),
        params.atlas.w, params.gain);
}

// cube_uv_texel of the passes at roughness 0 (the atlas's sharpest level).
float2 sharp_texel(float3 d) {
    let a = abs(d);
    float face;
    float2 uv;
    if (a.x > a.z && a.x > a.y) {
        face = d.x > 0.0 ? 0.0 : 3.0;
        uv = float2(d.x > 0.0 ? d.z : -d.z, d.y) / a.x;
    } else if (a.x <= a.z && a.z > a.y) {
        face = d.z > 0.0 ? 2.0 : 5.0;
        uv = float2(d.z > 0.0 ? -d.x : d.x, d.y) / a.z;
    } else {
        face = d.y > 0.0 ? 1.0 : 4.0;
        uv = float2(-d.x, d.y > 0.0 ? -d.z : d.z) / a.y;
    }
    let size = exp2(params.atlas.z);
    uv = 0.5 * (uv + 1.0) * (size - 2.0) + 1.0;
    if (face > 2.0) { uv.y += size; face -= 3.0; }
    uv.x += face * size;
    return uv;
}

// The whole sky on a side facing n: vertex_cached_sky of the passes, where all of it is seen.
float3 sky_on_side(float3 n) {
    let t = normalize(cross(n, abs(n.y) > 0.9 ? float3(1.0, 0.0, 0.0) : float3(0.0, 1.0, 0.0)));
    let b = cross(n, t);
    float3 sum = float3(0.0);
    float count = 0.0;
    for (uint i = 0; i < 16; i++) {
        let u = (float(i) + 0.5) / 16.0;
        let phi = float(i) * 2.39996323;
        let d = sqrt(u) * (cos(phi) * t + sin(phi) * b) + sqrt(1.0 - u) * n;
        if (d.y > 0.0) {
            sum += max(atlas.SampleLevel(atlas_sampler, sharp_texel(d) * params.atlas.xy, 0.0).rgb, float3(0.0));
            count += 1.0;
        }
    }
    return sum / max(count, 1.0) * params.direct.w * 0.5;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main() {
    // +X -X +Y -Y +Z -Z
    const uint faces[6] = { 0, 3, 1, 4, 2, 5 };
    float3 cube[6];
    float3 around = float3(0.0);
    for (uint axis = 0; axis < 6; axis++) {
        float3 mean = atlas.SampleLevel(atlas_sampler, diffuse_texel(faces[axis]) * params.atlas.xy, 0.0).rgb;
        cube[axis] = map_gain(mean * 0.5);
        around += mean * (0.5 / 6.0);
    }
    let facing = max(map_gain(around + params.direct.rgb * 0.2) - map_gain(around), float3(0.0));
    let extra = float4(facing, params.sun.w);
    for (uint axis = 0; axis < 6; axis++) {
        model_sky[axis] = float4(cube[axis], axis < 4 ? extra[axis] : 0.0);
    }
    model_sky[6] = float4(params.sun.rgb, params.direct.w);
    model_sky[7] = params.direction;
    // For the relit light volume (model_light_volume.slang) and grid: the sky's own light.
    const float3 sides[6] = { float3(1.0, 0.0, 0.0), float3(-1.0, 0.0, 0.0), float3(0.0, 1.0, 0.0),
        float3(0.0, -1.0, 0.0), float3(0.0, 0.0, 1.0), float3(0.0, 0.0, -1.0) };
    for (uint side = 0; side < 6; side++) { model_sky[8 + side] = float4(sky_on_side(sides[side]), 0.0); }
    model_sky[14] = float4(0.0);
    model_sky[15] = float4(0.0);
    // What the models read beside that volume: no gain, the relit sun alone.
    for (uint side = 0; side < 6; side++) { model_sky[16 + side] = float4(1.0, 1.0, 1.0, 0.0); }
    model_sky[22] = float4(params.sun.rgb + params.open_sun.rgb, 1.0);
    model_sky[23] = params.direction;
}
