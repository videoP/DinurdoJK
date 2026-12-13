
struct VertexIn {
    [[vk::location(0)]] float2 position : TEXCOORD0;
    [[vk::location(1)]] float2 level : TEXCOORD1;
    uint instance : SV_InstanceID;
};struct VertexOut {
    float4 clip : SV_Position;
    [[vk::location(0)]] float2 grid : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
};float2 glsl_mod(float2 x, float y) {
    return x - y * floor(x / y);
}
