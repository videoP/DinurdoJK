struct VertexIn {
    [[vk::location(0)]] float2 position : POSITION;
    [[vk::location(1)]] float2 uv : TEXCOORD0;
    [[vk::location(2)]] float4 color : COLOR0;
    [[vk::location(3)]] float textured : TEXCOORD1;
};
struct VertexOut {
    float4 position : SV_Position;
    [[vk::location(0)]] float2 uv : TEXCOORD0;
    [[vk::location(1)]] float4 color : COLOR0;
    [[vk::location(2)]] float textured : TEXCOORD1;
};
[shader("vertex")] VertexOut vs_main(VertexIn input) {
    VertexOut o; o.position=float4(input.position,0,1);o.uv=input.uv;o.color=input.color;o.textured=input.textured;return o;
}
