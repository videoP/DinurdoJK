
struct RasterGlassTriangle {
    float4 a;
    float4 b;
    float4 c;
    float4 color_a;
    float4 color_b;
    float4 color_c;
};

struct RasterGlassSlot {
    uint4 header;
    RasterGlassTriangle triangles[64];
};

struct LegacyDynamicLighting {
    float3 diffuse_factor;
    float3 wet_specular;
};
