
struct VertexInput {
    [[vk::location(0)]] float3 position : TEXCOORD0;
    [[vk::location(1)]] float2 uv : TEXCOORD1;
    [[vk::location(2)]] uint blade_index : TEXCOORD2;
};

struct VertexOutput {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float3 world_position : TEXCOORD1;
    [[vk::location(2)]] float3 normal : TEXCOORD2;
    [[vk::location(3)]] float camera_distance_m : TEXCOORD3;
    [[vk::location(4)]] float blade_random : TEXCOORD4;
    [[vk::location(5)]] float3 baked_light : TEXCOORD5;
    [[vk::location(6)]] float4 ground_tint : TEXCOORD6;
    [[vk::location(7)]] nointerpolation uint fog_slot : TEXCOORD7;
    [[vk::location(10)]] nointerpolation float2 burn : TEXCOORD10;
};
