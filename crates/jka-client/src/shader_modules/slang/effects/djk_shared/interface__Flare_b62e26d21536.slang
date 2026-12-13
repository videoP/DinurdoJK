struct Flare {
    float4 origin_radius;
    float4 color;
    float4 normal;
    float4 fog;
};
struct FlareState {
    uint visible;
    uint last_frame;
    float fade_start;
    float pad;
};
[[vk::binding(0, 0)]] ConstantBuffer<FlareCamera> camera : register(b0, space0);
