struct NinjaProbeParams {
    float4x4 inverse_projection;
    float4x4 camera_world;
    float4 camera;
};

[[vk::binding(1, 3)]] ConstantBuffer<NinjaProbeParams> water_probe : register(b1, space3);
[[vk::binding(2, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> probe_out : register(u2, space3);
[[vk::binding(3, 3)]] RWStructuredBuffer<float4> probe_eye : register(u3, space3);
