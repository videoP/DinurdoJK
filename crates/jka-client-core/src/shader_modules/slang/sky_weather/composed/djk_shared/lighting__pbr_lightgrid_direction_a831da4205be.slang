
float3 pbr_lightgrid_direction(float3 encoded, float3 geometric_normal) {
    let direction = encoded * 2.0 - float3(1.0);
    if (dot(direction, direction) > 1e-5) {
        let normalized = normalize(direction);
        if (dot(normalized, geometric_normal) > 0.2) { return normalized; }
    }
    return geometric_normal;
}

VertexLightgridSample sample_vertex_static_lightgrid(float3 world_position, float3 geometric_normal) {
    VertexLightgridSample result = {};
    result.direction = float4(0.0);
    result.lighting = float4(0.0);
    let has_pbr_brdf_map = (material_flags() & (MATERIAL_FLAG_NORMAL_MAP | MATERIAL_FLAG_ROUGHNESS_MAP | MATERIAL_FLAG_METALLIC_MAP | MATERIAL_FLAG_SPECULAR_MAP)) != 0u;
    if (!PBR_VERTEX_LIGHTGRID
        || !ENABLE_PBR
        || !ENABLE_DELUXE
        || static_lightgrid.origin_enabled.w < 0.5
        || (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_VERTEX_LIT)) == 0u
        || !has_pbr_brdf_map) {
        return result;
    }
    let jka_position = float3(world_position.x, -world_position.z, world_position.y);
    let uvw = pbr_lightgrid_uvw(jka_position, static_lightgrid.origin_enabled.xyz,
        static_lightgrid.inv_size.xyz, static_lightgrid.bounds.xyz);
    let sampled = static_lightgrid_direction.SampleLevel(static_lightgrid_sampler, uvw, 0.0);
    if (sampled.a > 0.0) {

        let direction = pbr_lightgrid_direction(sampled.rgb, geometric_normal);
        result.direction = float4(direction, 1.0);
    }
    return result;
}

#ifndef DJK_ENABLE_LEGACY_DLIGHTS
#define DJK_ENABLE_LEGACY_DLIGHTS false
#endif
