
[[vk::binding(12, 1)]] Texture2D<float4> normal_texture : register(t12, space1);

[[vk::binding(13, 1)]] Texture2D<float4> roughness_texture : register(t13, space1);

[[vk::binding(14, 1)]] Texture2D<float4> height_texture : register(t14, space1);

[[vk::binding(15, 1)]] ConstantBuffer<SurfaceFogSettings> surface_fog : register(b15, space1);

[[vk::binding(16, 1)]] Texture2D<float4> metallic_texture : register(t16, space1);

[[vk::binding(17, 1)]] Texture2D<float4> specular_texture : register(t17, space1);

[[vk::binding(18, 1)]] Texture2D<float4> emissive_texture : register(t18, space1);

[[vk::binding(19, 1)]] TextureCube<float4> reflection_probe_texture : register(t19, space1);

[[vk::binding(20, 1)]] SamplerState reflection_probe_sampler : register(s20, space1);

[[vk::binding(36, 1)]] Texture2D<float4> environment_brdf : register(t36, space1);
