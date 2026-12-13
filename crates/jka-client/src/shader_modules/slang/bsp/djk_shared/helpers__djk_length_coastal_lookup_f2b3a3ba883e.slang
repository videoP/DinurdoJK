
[[vk::binding(6, 6)]] Texture2DArray<float4> ocean_interaction_field : register(t6, space6);

[[vk::binding(7, 6)]] ConstantBuffer<OceanInteractionDomains> ocean_interaction : register(b7, space6);

[[vk::binding(9, 6)]] ConstantBuffer<CoastalParams> coastal_params : register(b9, space6);

[[vk::binding(10, 6)]] StructuredBuffer<int4> coastal_lookup : register(t10, space6);

uint djk_length_coastal_lookup() { uint n, stride; coastal_lookup.GetDimensions(n,stride); return n; }

[[vk::binding(11, 6)]] ByteAddressBuffer coastal_surface : register(t11, space6);
