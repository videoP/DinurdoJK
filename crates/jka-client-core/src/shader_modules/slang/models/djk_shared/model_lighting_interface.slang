// Shared model family: model lighting interface.
#if DJK_MODEL_GLASS

struct EntityLightingSettings {
    uint4 values;
    float4 legacy_fog_color_depth;
    float4 legacy_fog_params;
    float4 cloud_shadow_sun;
    float4 weather_sun_direction;
    float4 weather_sun_radiance;
    float4 studio_lights[128];
    float4 studio_ambient;
    float4 studio_sun;
    float4 studio_sun_direction;
    float4 sky_world[8];
};
#else

struct EntityLightingSettings {
    uint4 values;
    float4 legacy_fog_color_depth;
    float4 legacy_fog_params;
    float4 cloud_shadow_sun;
    float4 weather_sun_direction;
    float4 weather_sun_radiance;
    float4 studio_lights[128];
    float4 studio_ambient;
    float4 studio_sun;
    float4 studio_sun_direction;
    float4 sky_world[8];
    float4 local_fogs[48];
    // r_snowWeatherLight: rgb sky hue (luminance-normalized), w 0 off, else 1 + sky contribution.
    float4 weather_light;
};
#endif
#if !DJK_MODEL_GLASS

[[vk::binding(2, 1)]] ConstantBuffer<EntityLightingSettings> entity_lighting : register(b2, space1);
#endif
#if DJK_MODEL_SKINNED
#if !DJK_MODEL_GLASS
#if !DJK_MODEL_ENCODED
[[vk::binding(0, 2)]] StructuredBuffer<BoneMatrix> bones : register(t0, space2);
#endif
[[vk::binding(1, 2)]] StructuredBuffer<SkinDraw> skin_draws : register(t1, space2);
#endif

struct SkinMotion {
    float4 axis0;
    float4 axis1;
    float4 axis2;
    float4 origin;
    uint4 params;
};
#if !DJK_MODEL_GLASS
#if !DJK_MODEL_ENCODED
[[vk::binding(16, 3)]] StructuredBuffer<BoneMatrix> previous_bones : register(t16, space3);
[[vk::binding(17, 3)]] StructuredBuffer<SkinMotion> skin_motion : register(t17, space3);
#endif
#endif
#endif
