
struct JkaPackedSample {
    float foam;
    float fresh;
    float foam_soft;
    float whitecap_share;
    float bubbles;
    float jacobian;
    float2 breakers;
};struct JkaPackedWake {
    float foam;
    float bubbles;
    float young;
};struct JkaPackedContact {
    float sky_share;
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
