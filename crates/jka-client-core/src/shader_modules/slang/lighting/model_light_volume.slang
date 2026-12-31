// The models' light volume under the world's relight rule (model_light_probes.rs): what lightmap_compose_generated.slang
// writes to a luxel, for each side of each light grid probe. The relit sun is the model shader's.
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/weather_light.slang"
#include "djk_shared/tw_water_grade.slang"

struct VolumeInfo {
    float4x4 light_from_world;
    float4 falloff_intensity; // w: light units per texel unit
    float4 volume_enabled_pad;
};

struct Params {
    float4 tone;     // r_bakedIndirectScale (0 in Live), saturation, power, highlight
    float4 ambient;  // w 1: the lamps are in
    float4 minlight; // w 1: the map's own sun is known
    WeatherLight weather;
};

[[vk::binding(0, 0)]] Texture3D<float4> source : register(t0, space0);      // cells x (1, 2, 3): sign in y, axis in z
[[vk::binding(1, 0)]] Texture3D<float4> daylight : register(t1, space0);    // one share per cell, or one for all
[[vk::binding(2, 0)]] ConstantBuffer<DjkWaterGrade> water_grade : register(b2, space0);
[[vk::binding(3, 0)]] Texture3D<float4> water_grade_lut : register(t3, space0);
[[vk::binding(4, 0)]] SamplerState linear_sampler : register(s4, space0);
[[vk::binding(5, 0)]] ConstantBuffer<VolumeInfo> info : register(b5, space0);
[[vk::binding(6, 0)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> relit : register(u6, space0);
[[vk::binding(7, 0)]] Texture3D<float4> probes : register(t7, space0);      // as source: rgb lamps, a sky seen
[[vk::binding(8, 0)]] StructuredBuffer<float4> model_sky : register(t8, space0); // model_sky_light.slang
[[vk::binding(9, 0)]] ConstantBuffer<Params> params : register(b9, space0);

#include "djk_shared/map_grade.slang"

// baked_indirect_tone of the compositor.
float3 retained(float3 rgb) {
    let level = max(weather_light_luminance(rgb), 0.0);
    float curve = 1.0;
    if (params.tone.z > 1.0001) {
        curve = lerp(pow(clamp(level, 0.0, 1.0), params.tone.z - 1.0), 1.0, smoothstep(0.35, 0.85, level) * params.tone.w);
    }
    return max(lerp(float3(level), rgb, params.tone.y) * (params.tone.x * curve), float3(0.0));
}

[shader("compute")]
[numthreads(4, 4, 4)]
void main(uint3 cell : SV_DispatchThreadID) {
    uint3 cells;
    relit.GetDimensions(cells.x, cells.y, cells.z);
    cells /= uint3(1, 2, 3);
    if (any(cell >= cells)) { return; }
    float4 own[6];
    float4 traced[6];
    float map_sun = 0.0;
    for (uint side = 0; side < 6; side++) {
        let at = int4(int3(cell + uint3(0, (side & 1) * cells.y, (side >> 1) * cells.z)), 0);
        own[side] = source.Load(at);
        traced[side] = probes.Load(at);
        map_sun = max(map_sun, own[side].a);
    }
    uint3 shares;
    daylight.GetDimensions(shares.x, shares.y, shares.z);
    let share = daylight.Load(int4(int3(cell % shares), 0)).r;
    let intensity = max(info.falloff_intensity.w, 1e-6);
    // The gain on what is kept of the map's own light: model_irradiance_volume_light of the models.
    let in_sun = clamp(map_sun * 2.0, 0.0, 1.0);
    let follows = clamp(model_sky[6].w, 0.0, 1.0) * (model_sky[7].w > 0.5 ? in_sun : 1.0);
    let extra = float3(model_sky[0].w, model_sky[1].w, model_sky[2].w);
    for (uint side = 0; side < 6; side++) {
        let toward = model_sky[7][side >> 1] * ((side & 1) == 0 ? 1.0 : -1.0);
        let gain = clamp(model_sky[side].rgb + extra * (max(toward, 0.0) * in_sun), float3(0.0), float3(4.0));
        var light = retained(own[side].rgb * (intensity * (1.0 - own[side].a * model_sky[3].w))) * lerp(float3(1.0), gain, follows);
        light += model_sky[8 + side].rgb * traced[side].a + params.ambient.rgb;
        light = weather_light_active(params.weather) ? weather_light_baked(params.weather, light, share, float3(0.0)) : light;
        light = max(light + traced[side].rgb * params.ambient.w, params.minlight.rgb);
        light = map_graded_daylight(light, share, linear_sampler);
        // Alpha: how far the relit sun reaches. What sees the sky, where the map's own sun is unknown.
        relit[cell + uint3(0, (side & 1) * cells.y, (side >> 1) * cells.z)] =
            float4(light / intensity, params.minlight.w > 0.5 ? own[side].a : traced[2].a);
    }
}
