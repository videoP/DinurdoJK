







struct ReceiverParams {
    float4 sun;
    float4 light;
    float4 plane;
    float4 absorption;
    float4 minimum[8];
    float4 maximum[8];
};[[vk::binding(0, 1)]] ConstantBuffer<ReceiverParams> receiver : register(b0, space1);
