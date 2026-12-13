
[[vk::binding(3, 2)]] ConstantBuffer<PbrSettings> pbr_settings : register(b3, space2);

[[vk::binding(4, 2)]] TextureCubeArray<float> local_shadow_texture : register(t4, space2);

[[vk::binding(5, 2)]] SamplerComparisonState local_shadow_sampler : register(s5, space2);
