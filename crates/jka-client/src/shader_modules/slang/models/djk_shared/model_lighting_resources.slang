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
[[vk::binding(7, 1)]] Texture2DArray<float> model_celestial_depth : register(t7, space1);
[[vk::binding(8, 1)]] SamplerComparisonState model_celestial_sampler : register(s8, space1);
[[vk::binding(9, 1)]] ConstantBuffer<ModelCelestialShadows> model_celestial : register(b9, space1);
#endif

struct ModelIrradianceVolumeSettings {
    float4x4 light_from_world;
    float4 falloff_intensity;
    float4 volume_enabled_pad;
};
#if !DJK_MODEL_GLASS
[[vk::binding(4, 1)]] Texture3D<float4> entity_irradiance_volume : register(t4, space1);
[[vk::binding(5, 1)]] ConstantBuffer<ModelIrradianceVolumeSettings> entity_irradiance_info : register(b5, space1);
[[vk::binding(6, 1)]] SamplerState entity_irradiance_sampler : register(s6, space1);

[[vk::binding(10, 1)]] Texture3D<float4> entity_indirect_probes : register(t10, space1);
[[vk::binding(11, 1)]] ConstantBuffer<ModelIrradianceVolumeSettings> entity_indirect_info : register(b11, space1);
#endif
