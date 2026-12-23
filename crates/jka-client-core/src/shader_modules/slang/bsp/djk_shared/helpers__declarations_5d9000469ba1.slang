
[[vk::binding(32, 1)]] ConstantBuffer<Material> additive_stage1 : register(b32, space1);

[[vk::binding(33, 1)]] ConstantBuffer<Material> additive_stage2 : register(b33, space1);

[[vk::binding(24, 1)]] SamplerState additive_clamp_sampler : register(s24, space1);
