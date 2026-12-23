struct LightingSettings {
    uint4 values; // enabled, light count, viewport width, viewport height
    uint4 local_shadows; // enabled, shadowed count, cubemap size, reserved
    uint4 feature_flags; // emissive area lights, voxel/probe GI, point/entity lights, reflection quality
    float4 map_ambient; // xyz q3map2 ambient RGB; w RT sample count
    float4 map_minlight; // source-.map q3map2 minlight RGB; unused by compute/fog consumers
    float4 baked_sun_direction_strength; // xyz toward old sun, w removal strength
    float4 baked_sun_radiance; // RGB old sun intensity / 255
    column_major float4x4 original_sun_shadow_view_proj;
    float4 original_sun_shadow_params; // x requested, y shadow texel size, z cache ready
    float4 baked_indirect_adjust; // x residual exposure, y residual saturation, z shadow PCF softness, w removal budget
    float4 baked_indirect_curve; // x gamma-like power in linear light, y highlight retention, zw reserved
    uint4 baked_sun_debug_mode; // x: 0 off, 1 removal amount, 2 old-sun visibility
    float4 runtime_sun_direction; // xyz toward sun; w 0..1 vanilla sky night blend
    float4 runtime_sun_radiance; // xyz radiance, w live BSP sunlight enabled

};
