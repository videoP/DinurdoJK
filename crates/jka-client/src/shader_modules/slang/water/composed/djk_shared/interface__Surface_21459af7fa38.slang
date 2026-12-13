

























































struct Surface {
    float4 frames[10];
    float4 clipmap;
    float4 detail;
    float4 fan;
    float4 absorption;
    float4 transmission;
    float4 crest_foam;
    float4 surface_foam;
    float4 shoreline_foam;
    float4 foam;
    float4 fog_color;
    float4 fog;
    float4 shadows;
    float4 reflections;
    float4 pigment;
    float4 weather;
    wp_naval_lights_PointLights lights;
    wp_naval_ocean_water_properties_WaterField water;
};[[vk::binding(0, 1)]] ConstantBuffer<Surface> surface : register(b0, space1);
