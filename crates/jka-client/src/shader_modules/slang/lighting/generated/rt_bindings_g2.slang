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
[[vk::binding(8,2)]] RaytracingAccelerationStructure rt_shadow_scene : register(t8, space2);
[[vk::binding(9,2)]] StructuredBuffer<RtAlphaVertex> rt_alpha_vertices : register(t9, space2);
[[vk::binding(10,2)]] StructuredBuffer<uint> rt_alpha_indices : register(t10, space2);
[[vk::binding(11,2)]] StructuredBuffer<RtAlphaGeometry> rt_alpha_geometries : register(t11, space2);
[[vk::binding(12,2)]] StructuredBuffer<RtAlphaMaterial> rt_alpha_materials : register(t12, space2);
[[vk::binding(13,2)]] StructuredBuffer<RtAlphaTexture> rt_alpha_textures : register(t13, space2);
[[vk::binding(14,2)]] StructuredBuffer<uint> rt_alpha_texels : register(t14, space2);
