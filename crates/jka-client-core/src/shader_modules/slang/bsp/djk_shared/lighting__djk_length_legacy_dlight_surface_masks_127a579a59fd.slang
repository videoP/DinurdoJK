
[[vk::binding(16, 2)]] StructuredBuffer<uint> legacy_dlight_surface_masks : register(t16, space2);

uint djk_length_legacy_dlight_surface_masks() { uint n, stride; legacy_dlight_surface_masks.GetDimensions(n,stride); return n; }
