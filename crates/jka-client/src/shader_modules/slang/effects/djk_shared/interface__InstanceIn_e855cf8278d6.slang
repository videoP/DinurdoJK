
struct InstanceIn {
    [[vk::location(0)]] float4 origin : TEXCOORD0;
    [[vk::location(1)]] float4 left : TEXCOORD1;
    [[vk::location(2)]] float4 up : TEXCOORD2;
    [[vk::location(3)]] float4 color : TEXCOORD3;
};
