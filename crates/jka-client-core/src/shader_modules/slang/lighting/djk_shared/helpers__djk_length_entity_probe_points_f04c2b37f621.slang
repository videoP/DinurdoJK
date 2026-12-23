
[[vk::binding(23, 1)]] StructuredBuffer<float4> entity_probe_points : register(t23, space1);

uint djk_length_entity_probe_points() { uint n, stride; entity_probe_points.GetDimensions(n,stride); return n; }

[[vk::binding(24, 1)]] StructuredBuffer<uint> entity_probe_indices : register(t24, space1);

uint djk_length_entity_probe_indices() { uint n, stride; entity_probe_indices.GetDimensions(n,stride); return n; }

[[vk::binding(25, 1)]] ConstantBuffer<EntityProbeUpdate> entity_probe_update : register(b25, space1);

[[vk::binding(26, 1)]] RWStructuredBuffer<float4> entity_probe_history : register(u26, space1);

uint djk_length_entity_probe_history() { uint n, stride; entity_probe_history.GetDimensions(n,stride); return n; }

[[vk::binding(27, 1)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> entity_probe_out : register(u27, space1);
