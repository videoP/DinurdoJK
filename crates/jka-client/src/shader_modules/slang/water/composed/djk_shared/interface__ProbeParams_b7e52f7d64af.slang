














struct ProbeParams {
    float4x4 inverse_projection;
    float4x4 camera_world;
    float4 camera;
};[[vk::binding(0, 3)]] ConstantBuffer<ProbeParams> probe : register(b0, space3);
[[vk::binding(1, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> probe_out : register(u1, space3);
