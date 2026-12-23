// Shared model family: model lighting resources.

struct ModelCelestialShadows {
    float4x4 view_proj[4];
    float4 split_depths;
    float4 light_direction_enabled;
    float4 params;
    float4 camera_forward;
    float4 cascade_texel_sizes;
    float4 bevy_params;
    uint4 dynamic_coverage[4];
};
#if !DJK_MODEL_GLASS
[[vk::binding(7, 4)]] Texture2DArray<float> model_celestial_depth : register(t7, space4);
[[vk::binding(8, 4)]] SamplerComparisonState model_celestial_sampler : register(s8, space4);
[[vk::binding(9, 4)]] ConstantBuffer<ModelCelestialShadows> model_celestial : register(b9, space4);
#endif

// Blue Water cloud shadow map, shared with the world pass (bsp forward_cloud_shadows.slang).
struct ModelCloudShadow {
    float3 sun_direction;
    float strength;
    float2 wind_offset;
    float2 camera;
    float size;
    float enabled;
    float2 padding;
    float4 clearing;
    float4 transform;
};
#if !DJK_MODEL_GLASS
[[vk::binding(12, 4)]] Texture2D<float4> model_cloud_map : register(t12, space4);
[[vk::binding(13, 4)]] SamplerState model_cloud_sampler : register(s13, space4);
[[vk::binding(14, 4)]] ConstantBuffer<ModelCloudShadow> model_cloud : register(b14, space4);
#endif

// Reflected water light, shared with the world pass (bsp water_caustics.slang).
struct ModelWaterCaustics {
    float4 sun;
    float4 radiance;
    float4 field;
    float4 shape;
};
#if !DJK_MODEL_GLASS
[[vk::binding(26, 4)]] Texture2D<float2> model_water_field : register(t26, space4);
[[vk::binding(27, 4)]] Texture2D<float4> model_water_fine : register(t27, space4);
[[vk::binding(28, 4)]] Texture2D<float4> model_water_broad : register(t28, space4);
[[vk::binding(29, 4)]] SamplerState model_water_sampler : register(s29, space4);
[[vk::binding(30, 4)]] ConstantBuffer<ModelWaterCaustics> model_water : register(b30, space4);
#endif

struct ModelIrradianceVolumeSettings {
    float4x4 light_from_world;
    float4 falloff_intensity;
    float4 volume_enabled_pad;
};
#if !DJK_MODEL_GLASS
[[vk::binding(4, 4)]] Texture3D<float4> entity_irradiance_volume : register(t4, space4);
[[vk::binding(5, 4)]] ConstantBuffer<ModelIrradianceVolumeSettings> entity_irradiance_info : register(b5, space4);
[[vk::binding(6, 4)]] SamplerState entity_irradiance_sampler : register(s6, space4);

[[vk::binding(10, 4)]] Texture3D<float4> entity_indirect_probes : register(t10, space4);
[[vk::binding(11, 4)]] ConstantBuffer<ModelIrradianceVolumeSettings> entity_indirect_info : register(b11, space4);
#endif

#include "tidewater_receiver.slang"
