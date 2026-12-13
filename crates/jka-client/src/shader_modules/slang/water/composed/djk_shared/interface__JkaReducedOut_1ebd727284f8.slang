
struct JkaReducedOut {
    [[vk::location(0)]] float4 color : SV_Target0;
    [[vk::location(1)]] float4 glitter : SV_Target1;
    [[vk::location(2)]] float4 transfer : SV_Target2;
};struct JkaWaterBoundary {
    float4 bounds;
    float4 depth;
    uint4 counts;
    float4 scale;
    uint4 tiles;
    uint4 pvs[8];
    float4 triangles[512];
    float4 sky[16];
    uint4 candidates[128];
    float4 sky_uv;
    float4 sky_plane;
    float4 shelf;
};[[vk::binding(16, 1)]] ConstantBuffer<JkaWaterBoundary> jka_boundary : register(b16, space1);
