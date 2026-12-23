

float sample_local_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
if ((!ENABLE_LOCAL_SHADOWS || lighting_settings.local_shadows.x == 0u || light.shadow.x < 0.5)) {
        return 1.0;
    }
    let from_light = world_position - light.position_radius.xyz;
    let radial_distance = length(from_light);
    let far_plane = max(light.position_radius.w, LOCAL_SHADOW_NEAR + 1.0);
    if ((radial_distance <= LOCAL_SHADOW_NEAR || radial_distance >= far_plane)) {
        return 1.0;
    }
    let abs_delta = abs(from_light);
    let major_distance = max(max(abs_delta.x, abs_delta.y), abs_delta.z);
    if ((major_distance <= LOCAL_SHADOW_NEAR)) {
        return 1.0;
    }
    let direction = from_light / radial_distance;
    let to_light = -direction;
    let slope = 1.0 - max(dot(normalize(receiver_normal), to_light), 0.0);
    
    
    let biased_distance=max(major_distance-(0.5+1.0*slope),LOCAL_SHADOW_NEAR);
    let depth_ref = far_plane / (far_plane - LOCAL_SHADOW_NEAR)
        - (far_plane * LOCAL_SHADOW_NEAR) / ((far_plane - LOCAL_SHADOW_NEAR) * biased_distance);
    let helper = djk_select(float3(1.0, 0.0, 0.0), float3(0.0, 1.0, 0.0), abs(direction.y) < 0.9);
    let tangent = normalize(cross(direction, helper));
    let bitangent = normalize(cross(direction, tangent));
    let spread = 1.6 / float(max(lighting_settings.local_shadows.z, 1u));
    let shadow_index = uint(light.shadow.x - 1.0);
    var visibility = 0.0;
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction + tangent * spread + bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction - tangent * spread + bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction + tangent * spread - bitangent * spread, shadow_index, depth_ref);
    visibility += textureSampleCompareLevel(local_shadow_texture, local_shadow_sampler, direction - tangent * spread - bitangent * spread, shadow_index, depth_ref);
    return visibility * 0.25;
}
