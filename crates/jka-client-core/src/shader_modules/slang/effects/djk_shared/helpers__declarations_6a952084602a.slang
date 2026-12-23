[[vk::binding(11, 1)]] ConstantBuffer<GrassUniform_tuft_params> tuft_params : register(b11, space1);
[[vk::binding(12, 1)]] Texture2D<uint4> grass_burn_field : register(t12, space1);
[[vk::binding(0, 2)]] Texture2DArray<float> shadow_texture : register(t0, space2);
[[vk::binding(1, 2)]] SamplerComparisonState shadow_sampler : register(s1, space2);
[[vk::binding(2, 2)]] ConstantBuffer<ShadowSettings> shadow_settings : register(b2, space2);
[[vk::binding(7, 2)]] Texture2DArray<float> sky_admission_texture : register(t7, space2);
