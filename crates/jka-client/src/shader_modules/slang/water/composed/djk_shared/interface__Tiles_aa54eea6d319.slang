







struct Tiles {
    uint4 table;
    uint4 counts;
};[[vk::binding(1, 0)]] StructuredBuffer<float4> water : register(t1, space0); 
[[vk::binding(3, 0)]] RWStructuredBuffer<float4> output_water : register(u3, space0);
