[[vk::binding(0, 0)]] ConstantBuffer<CaptureParams> capture : register(b0, space0);
[[vk::binding(1, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> output_crest : register(u1, space0);
[[vk::binding(2, 0)]] StructuredBuffer<float4> contact_points : register(t2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<uint> contact_flags : register(u3, space0);
