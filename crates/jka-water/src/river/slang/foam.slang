// Selected native live primary foam graph. Copyright Epic Games, Inc.
// All Rights Reserved. foam-reference.json; no replacement foam/noise producer.

struct RiverFoamSettings {
    float4 fits;
    float4 velocity;
    float4 presentation;
    float4 shading;
    float4 base_color;
    float4 scattering_color;
    float4 scattering_velocity;
};

struct RiverFoam {
    float3 normal;
    float mask;
    float scattering_mask;
    float total;
    float opacity;
    float3 scattering;
};

RiverFoam djk_make_RiverFoam(float3 v_normal, float v_mask, float v_scattering_mask, float v_total, float v_opacity, float3 v_scattering) { RiverFoam r = (RiverFoam)0; r.normal = v_normal; r.mask = v_mask; r.scattering_mask = v_scattering_mask; r.total = v_total; r.opacity = v_opacity; r.scattering = v_scattering; return r; }

struct RiverFoamAttributes {
    float3 base_color;
    float roughness;
    float specular;
    float opacity;
};

RiverFoamAttributes djk_make_RiverFoamAttributes(float3 v_base_color, float v_roughness, float v_specular, float v_opacity) { RiverFoamAttributes r = (RiverFoamAttributes)0; r.base_color = v_base_color; r.roughness = v_roughness; r.specular = v_specular; r.opacity = v_opacity; return r; }

RiverFoamAttributes river_foam_attributes(RiverFoamAttributes incoming, RiverFoam foam, RiverFoamSettings s) {
    return djk_make_RiverFoamAttributes(lerp(incoming.base_color,s.base_color.xyz,foam.opacity),lerp(incoming.roughness,s.shading.y,foam.opacity),lerp(incoming.specular,s.shading.z,foam.opacity),incoming.opacity+foam.opacity);
}
