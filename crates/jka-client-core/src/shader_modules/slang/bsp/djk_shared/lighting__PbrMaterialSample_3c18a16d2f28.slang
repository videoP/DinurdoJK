
struct PbrMaterialSample {
    float roughness;
    float metallic;
    float ao;
    float3 dielectric_f0;
    float specular_scale;
};

struct PbrSurface {
    float3 geometric_n;
    float3 n;
    float3 specular_n;
    float3 v;
    float roughness;
    float metallic;
    float ao;
    float3 f0;
    float3 baked_f0;
};
