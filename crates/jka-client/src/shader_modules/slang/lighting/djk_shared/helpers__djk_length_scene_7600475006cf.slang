
uint djk_length_scene() { uint n, stride; scene.GetDimensions(n,stride); return n; }

[[vk::binding(6, 0)]] StructuredBuffer<RtAlphaVertex> rt_alpha_vertices : register(t6, space0);
