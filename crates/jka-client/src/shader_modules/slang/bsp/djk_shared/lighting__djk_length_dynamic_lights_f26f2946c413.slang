
[[vk::binding(0, 2)]] StructuredBuffer<PointLight> dynamic_lights : register(t0, space2);

uint djk_length_dynamic_lights() { uint n, stride; dynamic_lights.GetDimensions(n,stride); return n; }
