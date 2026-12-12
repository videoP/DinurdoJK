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

float4 static_csm_composed_sun(float3 lightmap, float flux, VertexOut input) {
    if ((lighting_settings.baked_sun_debug_mode.z & 8u) == 0u || lighting_settings.runtime_sun_radiance.w < 0.5) {
        return float4(0.0);
    }
    let depth = max(dot(input.world_position - camera.camera_pos_time.xyz,
        normalize(shadow_settings.camera_forward.xyz)), 0.0);
    let far = shadow_settings.split_depths[uint(clamp(int(shadow_settings.bevy_params.w + 0.5), 1, 4) - 1)];
    let inside = 1.0 - smoothstep(far * 0.85, far, depth);
    if (inside <= 0.0) { return float4(0.0); }
    let aux = static_sun_aux.SampleLevel(lightmap_sampler, input.lightmap_uv, 0.0);
    if (aux.g > 0.5) { return float4(0.0); }
    let unshadowed = flux + aux.r * 4.0;
    let radiance = lighting_settings.runtime_sun_radiance.rgb;
    let csm = max(lightmap + radiance * (unshadowed * sun_shadow_transmission(input, input.world_normal) - flux), float3(0.0));
    if (inside >= 1.0) { return float4(csm, 1.0); }
    var baked = lightmap;
    if (flux > 0.0) {
        baked = max(lightmap - radiance * flux * (1.0 - lightmap_moving_sun_visibility(input)) * shadow_settings.params.z, float3(0.0));
    }
    return float4(lerp(baked, csm, inside), 1.0);
}

float3 shade_composed_sun(float3 lightmap, float flux, VertexOut input) {
    let static_csm = static_csm_composed_sun(lightmap, flux, input);
    if (static_csm.w > 0.5) { return static_csm.rgb; }
    if (flux <= 0.0) { return lightmap; }
    let visibility = lightmap_moving_sun_visibility(input);
    if (lighting_settings.runtime_sun_radiance.w > 0.5) {
        return max(lightmap-lighting_settings.runtime_sun_radiance.rgb*flux*(1.0-visibility)*shadow_settings.params.z,float3(0.0));
    }
    if (visibility >= 0.9999) { return lightmap; }

    let moving_fraction = clamp(flux, 0.0, 1.0);
    return lightmap-max(lightmap-baked_local_total(input),float3(0.0))*moving_fraction*(1.0-visibility);
}
