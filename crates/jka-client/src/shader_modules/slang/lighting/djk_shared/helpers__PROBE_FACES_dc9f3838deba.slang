
[[vk::binding(23, 0)]] ConstantBuffer<ProbeUpdate> probe_update : register(b23, space0);

[[vk::binding(24, 0)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> probe_out : register(u24, space0);

static const float3 PROBE_FACES[6] = {
    float3(1.0, 0.0, 0.0), float3(-1.0, 0.0, 0.0),
    float3(0.0, 1.0, 0.0), float3(0.0, -1.0, 0.0),
    float3(0.0, 0.0, 1.0), float3(0.0, 0.0, -1.0)
};
