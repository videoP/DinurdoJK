
[[vk::binding(6, 2)]] Texture3D<float4> static_lightgrid_direction : register(t6, space2);

[[vk::binding(8, 2)]] SamplerState static_lightgrid_sampler : register(s8, space2);

[[vk::binding(9, 2)]] ConstantBuffer<StaticLightGridSettings> static_lightgrid : register(b9, space2);
