
[[vk::binding(24, 0)]] [[vk::image_format(DJK_GI_FORMAT)]] RWTexture2D<float4> filter_dst : register(u24, space0);

[[vk::binding(25, 0)]] ConstantBuffer<uint4> filter_stride : register(b25, space0);

[[vk::binding(26, 0)]] RWStructuredBuffer<float4> filter_guides : register(u26, space0);

uint djk_length_filter_guides() { uint n, stride; filter_guides.GetDimensions(n,stride); return n; }
