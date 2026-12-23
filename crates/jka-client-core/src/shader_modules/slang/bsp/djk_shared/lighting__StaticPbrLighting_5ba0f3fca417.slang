
struct StaticPbrLighting {
    float3 diffuse_factor;
    float3 specular;
    float3 ibl_radiance;
};

struct ShadowSettings {
    float4x4 view_proj[4];
    float4 split_depths;
    float4 light_direction_enabled;
    float4 params;
    float4 camera_forward;
    float4 cascade_texel_sizes;
    float4 bevy_params;
    uint4 dynamic_coverage[4];
};
