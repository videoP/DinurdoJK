
[[vk::binding(0, 2)]] StructuredBuffer<PointLight> dynamic_lights : register(t0, space2);

uint djk_length_dynamic_lights() { uint n, stride; dynamic_lights.GetDimensions(n,stride); return n; }

[[vk::binding(2, 2)]] ConstantBuffer<LightingSettings> lighting_settings : register(b2, space2);

[[vk::binding(6, 2)]] Texture3D<float4> static_lightgrid_direction : register(t6, space2);

[[vk::binding(8, 2)]] SamplerState static_lightgrid_sampler : register(s8, space2);

[[vk::binding(9, 2)]] ConstantBuffer<StaticLightGridSettings> static_lightgrid : register(b9, space2);
