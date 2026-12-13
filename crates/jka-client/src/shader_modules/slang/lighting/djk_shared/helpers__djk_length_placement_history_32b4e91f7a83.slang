
[[vk::binding(19, 1)]] ConstantBuffer<PlacementParams> placement : register(b19, space1);

[[vk::binding(20, 1)]] Texture2D<float> prepass_depth : register(t20, space1);

[[vk::binding(21, 1)]] Texture2D<float4> prepass_normals : register(t21, space1);

[[vk::binding(22, 1)]] RWStructuredBuffer<float> placement_history : register(u22, space1);

uint djk_length_placement_history() { uint n, stride; placement_history.GetDimensions(n,stride); return n; }
