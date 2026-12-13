struct RiverSprayControls {
    float4 grid;
    float4 sim;
    float4 water;
    float4 frame;
    uint4 counters;
    float4 view[4];
    float4 previous[4];
};
[[vk::binding(0, 0)]] ConstantBuffer<RiverSprayControls> spray : register(b0, space0);
