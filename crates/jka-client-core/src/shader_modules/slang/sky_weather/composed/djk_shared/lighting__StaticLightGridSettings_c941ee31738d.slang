
struct StaticLightGridSettings {
    float4 origin_enabled;
    float4 inv_size;
    float4 bounds;
};

[[vk::binding(9, 2)]] ConstantBuffer<StaticLightGridSettings> static_lightgrid;
