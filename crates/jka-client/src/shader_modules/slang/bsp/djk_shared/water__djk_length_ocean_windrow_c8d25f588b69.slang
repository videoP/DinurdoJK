
[[vk::binding(5, 6)]] StructuredBuffer<float> ocean_windrow : register(t5, space6);

uint djk_length_ocean_windrow() { uint n, stride; ocean_windrow.GetDimensions(n,stride); return n; }

[[vk::binding(14, 6)]] StructuredBuffer<float> ocean_windrow_medium : register(t14, space6);

uint djk_length_ocean_windrow_medium() { uint n, stride; ocean_windrow_medium.GetDimensions(n,stride); return n; }

[[vk::binding(15, 6)]] StructuredBuffer<float> ocean_windrow_far : register(t15, space6);

uint djk_length_ocean_windrow_far() { uint n, stride; ocean_windrow_far.GetDimensions(n,stride); return n; }
