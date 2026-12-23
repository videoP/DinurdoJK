
float3 rt_candidate_glass_throughput(RayIntersection candidate) {
    let geometry_index = candidate.instance_custom_data + candidate.geometry_index;
    let geometry = rt_alpha_geometries[geometry_index];
    let material = rt_alpha_materials[geometry.values.z];
    let first_index = geometry.values.y + candidate.primitive_index * 3u;
    let first_vertex = geometry.values.x;
    let i0 = first_vertex + rt_alpha_indices[first_index];
    let i1 = first_vertex + rt_alpha_indices[first_index + 1u];
    let i2 = first_vertex + rt_alpha_indices[first_index + 2u];
    let v0 = rt_alpha_vertices[i0];
    let v1 = rt_alpha_vertices[i1];
    let v2 = rt_alpha_vertices[i2];
    let bary = float3(
        1.0 - candidate.barycentrics.x - candidate.barycentrics.y,
        candidate.barycentrics.x,
        candidate.barycentrics.y
    );
    let object_position = v0.position_u.xyz * bary.x
        + v1.position_u.xyz * bary.y
        + v2.position_u.xyz * bary.z;
    let object_normal = v0.normal_v.xyz * bary.x
        + v1.normal_v.xyz * bary.y
        + v2.normal_v.xyz * bary.z;
    let base_uv = float2(
        v0.position_u.w * bary.x + v1.position_u.w * bary.y + v2.position_u.w * bary.z,
        v0.normal_v.w * bary.x + v1.normal_v.w * bary.y + v2.normal_v.w * bary.z
    );
    let lightmap_uv = v0.lightmap_alpha.xy * bary.x
        + v1.lightmap_alpha.xy * bary.y
        + v2.lightmap_alpha.xy * bary.z;
    let vertex_alpha = v0.lightmap_alpha.z * bary.x
        + v1.lightmap_alpha.z * bary.y
        + v2.lightmap_alpha.z * bary.z;
    let world_position = mul(candidate.object_to_world, float4(object_position, 1.0));
    let world_normal = mul(candidate.object_to_world, float4(object_normal, 0.0));
    let uv = rt_alpha_generated_uv(material, base_uv, lightmap_uv, world_position, world_normal);
    var alpha_multiplier = material.color.a;

    if ((material.header.z & MATERIAL_FLAG_ALPHA_VERTEX) != 0u) {
        alpha_multiplier *= vertex_alpha;
    } else if ((material.header.z & MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX) != 0u) {
        alpha_multiplier *= (1.0 - vertex_alpha);
    }
    let sampled = rt_sample_rgba(material.tex_record.x, uv);
    let alpha = clamp(sampled.a * alpha_multiplier, 0.0, 1.0);

    let opacity = select(alpha >= 0.98 || material.tex_record.z != 0u, 0.25, alpha);
    let srgb = clamp(sampled.rgb, float3(0.0), float3(1.0));
    let linear = select(srgb > float3(0.04045), pow((srgb + 0.055) / 1.055, float3(2.4)), srgb / 12.92);
    return clamp(linear * material.color.rgb, float3(0.0), float3(1.0)) * (1.0 - opacity);
}
