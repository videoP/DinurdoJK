// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
struct RtAlphaVertex {
    float4 position_u;
    float4 normal_v;
    float4 lightmap_alpha;
};
struct RtAlphaGeometry {
    uint4 values;
};
struct RtAlphaMaterial {
    uint4 header;
    float4 vector_s;
    float4 vector_t;
    float4 mods[8];
    float4 color;
    float4 params;
    uint4 tex_record;
};
struct RtAlphaTexture {
    uint4 values;
};
[[vk::binding(8,3)]] RaytracingAccelerationStructure rt_shadow_scene : register(t8, space3);
[[vk::binding(9,3)]] StructuredBuffer<RtAlphaVertex> rt_alpha_vertices : register(t9, space3);
[[vk::binding(10,3)]] StructuredBuffer<uint> rt_alpha_indices : register(t10, space3);
[[vk::binding(11,3)]] StructuredBuffer<RtAlphaGeometry> rt_alpha_geometries : register(t11, space3);
[[vk::binding(12,3)]] StructuredBuffer<RtAlphaMaterial> rt_alpha_materials : register(t12, space3);
[[vk::binding(13,3)]] StructuredBuffer<RtAlphaTexture> rt_alpha_textures : register(t13, space3);
[[vk::binding(14,3)]] StructuredBuffer<uint> rt_alpha_texels : register(t14, space3);
