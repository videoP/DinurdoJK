
struct SkinDraw {
    float4 axis0;
    float4 axis1;
    float4 axis2;
    float4 origin;
    float4 color;
    uint4 params;
    float4 classic_ambient;
    float4 classic_directed;
    float4 classic_direction;
    float4 classic_sun_directed;
    float4 classic_sun_direction;
    float4 uv_xform;
    float4 uv_cross;
    float4 spec_light;
    float4 spec_viewer;
    float4 jiggle0;
    float4 jiggle1;
    float4 jiggle2;
    float4 jiggle3;
    float4 jiggle4;
    float4 source_phong;
    float4 source_fresnel;
    float4 water_bands0;
    float4 water_bands1;
    float4 water_base;
    float4 deform_ops[6];
};
