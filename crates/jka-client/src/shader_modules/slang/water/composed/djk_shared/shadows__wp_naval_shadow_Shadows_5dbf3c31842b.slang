
struct wp_naval_shadow_Shadows {
    wp_naval_shadow_ShadowMap maps[8];
    float4 focus;
    float4 settings;
    float4 toward_light;
    float4 seam;
};[[vk::binding(1, 0)]] ConstantBuffer<wp_naval_shadow_Shadows> wp_naval_shadow_shadows : register(b1, space0);


[[vk::binding(2, 0)]] Texture2DArray<float> wp_naval_shadow_shadow_cascades : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float> wp_naval_shadow_shadow_wide : register(t3, space0);

[[vk::binding(4, 0)]] SamplerComparisonState wp_naval_shadow_shadow_sampler : register(s4, space0);


struct wp_naval_shadow_SunOccluders {
    float4 axis_u;
    float4 axis_v;
    float4 axis_d;
    float4 params;
};[[vk::binding(8, 0)]] StructuredBuffer<uint> wp_naval_shadow_sun_occluder_texels : register(t8, space0);
[[vk::binding(9, 0)]] ConstantBuffer<wp_naval_shadow_SunOccluders> wp_naval_shadow_sun_occluders : register(b9, space0);
