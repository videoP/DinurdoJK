
[[vk::binding(0, 0)]] ConstantBuffer<SurfelCamera> camera : register(b0, space0);

[[vk::binding(13, 0)]] StructuredBuffer<SurfelLight> source_lights : register(t13, space0);

uint djk_length_source_lights() { uint n, stride; source_lights.GetDimensions(n,stride); return n; }
