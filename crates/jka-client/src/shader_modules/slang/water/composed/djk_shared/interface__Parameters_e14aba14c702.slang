


struct Parameters {
    uint4 dimensions;
    uint4 simulation;
    float4 heights;
    float4 controls;
    float4 grid;
    float4 zone;
};struct Pixel {
    float4 depths;
    float4 velocity;
};[[vk::binding(0, 0)]] ConstantBuffer<Parameters> p : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<Pixel> input_pixels : register(t1, space0);
