
[[vk::binding(1, 5)]] SamplerState ocean_scene_sampler : register(s1, space5);

[[vk::binding(2, 5)]] Texture2D<float4> ocean_scene_depth : register(t2, space5);

[[vk::binding(3, 5)]] ConstantBuffer<OceanOptics> ocean_optics : register(b3, space5);
