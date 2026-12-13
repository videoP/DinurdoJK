





struct Commit {
    int4 cells;
    uint4 slot;
    float4 contour_floor;
    float4 cameras[5];
};[[vk::binding(0, 0)]] ConstantBuffer<Commit> commit : register(b0, space0);
