
[[vk::binding(18, 2)]] StructuredBuffer<float2> static_ao_atlas_uv : register(t18, space2);

uint djk_length_static_ao_atlas_uv() { uint n, stride; static_ao_atlas_uv.GetDimensions(n,stride); return n; }
