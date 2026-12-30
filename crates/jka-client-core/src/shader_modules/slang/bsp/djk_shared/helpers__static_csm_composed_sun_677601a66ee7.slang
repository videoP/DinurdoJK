
float4 static_csm_composed_sun(float3 lightmap, float flux, VertexOut input, float4 refined) {
if ((lighting_settings.baked_sun_debug_mode.z & 8u) == 0u || (!ENABLE_RUNTIME_CELESTIAL || lighting_settings.runtime_sun_radiance.w < 0.5)) {
        return float4(0.0);
    }
    let depth = max(dot(input.world_position - camera.camera_pos_time.xyz,
        normalize(shadow_settings.camera_forward.xyz)), 0.0);
    let far = shadow_settings.split_depths[uint(clamp(int(shadow_settings.bevy_params.w + 0.5), 1, 4) - 1)];
    let inside = 1.0 - smoothstep(far * 0.85, far, depth);
    if (inside <= 0.0) { return float4(0.0); }
    let aux = textureSampleLevel(static_sun_aux, lightmap_sampler, input.lightmap_uv, 0.0);
    if (aux.g > 0.5) { return float4(0.0); }
    let unshadowed = flux + aux.r * 4.0;
    let radiance = lighting_settings.runtime_sun_radiance.rgb;
    VertexOut shadow_input = input;
    shadow_input.world_position = twShadow(input.world_position, input.world_normal, input.clip_position.xy);
    let sun_visible = sun_shadow_transmission(shadow_input, input.world_normal);
    var csm = max(lightmap + radiance * (unshadowed * sun_visible - flux), float3(0.0));
    if (ENABLE_WATER_DIRECT) {
        csm = max((lightmap - radiance * flux) * twAmbient(input.world_position, input.world_normal) + radiance * unshadowed * sun_visible * twDirect(input.world_position, input.world_normal), float3(0.0));
    }
    relit_sun_light = radiance * (unshadowed * sun_visible);
    if (inside >= 1.0) { return float4(csm, 1.0); }
    var baked = refined.rgb;
    float3 baked_sun = float3(0.0);
    if (refined.a > 0.0) {
        let shadowed = (1.0 - lightmap_moving_sun_visibility(input)) * shadow_settings.params.z;
        baked = max(refined.rgb - radiance * refined.a * shadowed, float3(0.0));
        baked_sun = radiance * refined.a * (1.0 - shadowed);
    }
    relit_sun_light = lerp(baked_sun, relit_sun_light, inside);
    return float4(lerp(baked, csm, inside), 1.0);
}


float3 shade_composed_sun(float3 lightmap, float flux, VertexOut input) {
    if ((lighting_settings.baked_sun_debug_mode.w & (1u<<11u))!=0u) {
        float support=adaptive_sun_lookup(input.lightmap_uv).y;
        return lerp(float3(0.13,0.02,0.02),float3(0.05,1.0,0.15),support);
    }
let refined=refine_composed_sun(lightmap,flux,input);
    let static_csm = static_csm_composed_sun(lightmap, flux, input,refined);
    if (static_csm.w > 0.5) { return static_csm.rgb; }
    if (refined.a <= 0.0) { return refined.rgb; }
    let visibility = lightmap_moving_sun_visibility(input);
    if ((ENABLE_RUNTIME_CELESTIAL && lighting_settings.runtime_sun_radiance.w > 0.5)) {
        relit_sun_light = lighting_settings.runtime_sun_radiance.rgb * (refined.a * (1.0 - (1.0 - visibility) * shadow_settings.params.z));
        if (ENABLE_WATER_DIRECT) {
            let sun = lighting_settings.runtime_sun_radiance.rgb * refined.a;
            return max((refined.rgb - sun) * twAmbient(input.world_position, input.world_normal) + sun * (1.0 - (1.0-visibility)*shadow_settings.params.z) * twDirect(input.world_position, input.world_normal), float3(0.0));
        }
        return max(refined.rgb-lighting_settings.runtime_sun_radiance.rgb*refined.a*(1.0-visibility)*shadow_settings.params.z,float3(0.0));
    }
    if (visibility >= 0.9999) { return lightmap; }
    
    
    let moving_fraction = clamp(flux, 0.0, 1.0);
    return lightmap-max(lightmap-baked_local_total(input),float3(0.0))*moving_fraction*(1.0-visibility);
}
