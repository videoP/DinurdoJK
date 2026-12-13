
struct MinimalVertexOut {
    [[vk::invariant]] precise float4 clip_position : SV_Position;
    [[vk::location(0)]] centroid float2 uv : TEXCOORD0;
    [[vk::location(1)]] centroid float2 lightmap_uv : TEXCOORD1;
    [[vk::location(2)]] float4 color : TEXCOORD2;
    [[vk::location(3)]] float4 world_ao : TEXCOORD3;
    [[vk::location(4)]] float2 static_ao_uv : TEXCOORD4;
};
