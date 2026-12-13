
[[vk::binding(20, 0)]] [[vk::image_format(DJK_GI_FORMAT)]] RWTexture2D<float4> history_dst : register(u20, space0);

[[vk::binding(21, 0)]] RWStructuredBuffer<float> history_depth : register(u21, space0);

uint djk_length_history_depth() { uint n, stride; history_depth.GetDimensions(n,stride); return n; }

[[vk::binding(22, 0)]] ConstantBuffer<ScreenParams> screen_params : register(b22, space0);
