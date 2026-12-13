






















































#define DJK_WP03_ROW_REPRESENTED_WORLD_MATRICES
// WP03 continuation: translated from authoritative composed WGSL; source candidate, not backend validated.
bool static_sun_lightmap_receiver(VertexOut input) {
    return (lighting_settings.baked_sun_debug_mode.z & 1u) != 0u
        && (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && input.shell_kind == 0u
        && ((material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) != 0u || material_tc_gen() == 1u);
}

float sample_dynamic_cascade(float3 world_position, float3 normal, int cascade) {
    if (djkLayers(shadow_texture) < 9u) { return 1.0; }
    let coverage = shadow_settings.dynamic_coverage[uint(cascade)];
    let empty_region = asfloat(coverage);
    if (any(empty_region.xy > empty_region.zw)) { return 1.0; }
    let texel = shadow_settings.cascade_texel_sizes[uint(cascade)];
    let offset = normal * (shadow_settings.bevy_params.y * texel)
        - normalize(shadow_settings.light_direction_enabled.xyz) * shadow_settings.bevy_params.x;
#ifdef DJK_WP03_ROW_REPRESENTED_WORLD_MATRICES
    let clip = mul(float4(world_position + offset, 1.0), shadow_settings.view_proj[uint(cascade)]);
#else
    let clip = mul(shadow_settings.view_proj[uint(cascade)], float4(world_position + offset, 1.0));
#endif
    let ndc = clip.xyz / clip.w;
    let region = asfloat(coverage);
    if (any(ndc.xy < region.xy) || any(ndc.xy > region.zw)) { return 1.0; }
    if (ndc.z < 0.0 || ndc.z > 1.0) {
        return 1.0;
    }
    let uv = ndc.xy * float2(0.5,-0.5) + float2(0.5);
    return sample_shadow_map_bevy_castano(uv, ndc.z, cascade + 5);
}

float lightmap_moving_sun_visibility(VertexOut input) {
    if (!ENABLE_CASCADED_SHADOWS || shadow_settings.light_direction_enabled.w < 1.5 || shadow_settings.params.w < 0.5) { return 1.0; }
    let depth = max(dot(input.world_position-camera.camera_pos_time.xyz,
        normalize(shadow_settings.camera_forward.xyz)),0.0);
    var cascade = 0;
    if (depth > shadow_settings.split_depths.x) { cascade = 1; }
    if (depth > shadow_settings.split_depths.y) { cascade = 2; }
    if (depth > shadow_settings.split_depths.z) { cascade = 3; }
    if (depth > shadow_settings.split_depths[uint(cascade)]) { return 1.0; }
    var visibility = sample_dynamic_cascade(input.world_position,input.world_normal,cascade);
    if (cascade < 3) {
        let far = shadow_settings.split_depths[uint(cascade)];
        let near = (1.0-shadow_settings.bevy_params.z)*far;
        if (depth >= near) {
            let next = sample_dynamic_cascade(input.world_position,input.world_normal,cascade+1);
            visibility = lerp(visibility,next,(depth-near)/(far-near));
        }
    }
    return visibility;
}

// Independent paged, hardware-filtered celestial shadow corrections.
uint adaptive_sun_word(uint offset,uint width) {
    uint4 bytes=uint4(round(static_sun_detail.Load(int3(int(offset%width),int(offset/width),0))*255.0));
    return bytes.x | (bytes.y<<8u) | (bytes.z<<16u) | (bytes.w<<24u);
}
