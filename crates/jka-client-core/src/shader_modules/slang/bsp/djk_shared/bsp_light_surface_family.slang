

// @djk-relight-private receiver_signature
// @djk-relight-public
float3 light_bsp_surface(float3 coarse_lightmap, float flux, VertexOut input) {
    // The public static-receiver paths (early return, static CSM helper) apply the Tidewater hooks.
    let tw_static_unhooked = false;
// @djk-relight-end
let fully_realtime = (lighting_settings.baked_sun_debug_mode.w & (1u << 9u)) != 0u;
    let static_receiver = !fully_realtime && static_sun_lightmap_receiver(input);
// @djk-relight-private receiver_preparation
// @djk-relight-public
    float3 lightmap=coarse_lightmap;
    if (!fully_realtime && (lighting_settings.baked_sun_debug_mode.w & (1u<<15u))!=0u && baked_local_receiver(input)) {
        lightmap=max(lightmap+adaptive_local_delta(input.lightmap_uv),float3(0.0));
    }
    if (static_receiver
        && (lighting_settings.baked_sun_debug_mode.w & ((1u << 10u) | (1u << 11u) | 1u)) == 0u
        && (lighting_settings.baked_sun_debug_mode.z & 8u) == 0u
        && (flux <= 0.0 || !ENABLE_CASCADED_SHADOWS || shadow_settings.light_direction_enabled.w < 1.5)) {
        if (flux > 0.0 && (ENABLE_RUNTIME_CELESTIAL && lighting_settings.runtime_sun_radiance.w > 0.5)) {
            let water = twDirect(input.world_position, input.world_normal);
            relit_sun_light = lighting_settings.runtime_sun_radiance.rgb * flux * water;
            return max(lightmap, float3(0.0)) * water;
        }
        return lightmap * twDirect(input.world_position, input.world_normal);
    }
// @djk-relight-end
    let cached_vertex = (lighting_settings.baked_sun_debug_mode.w & (1u << 12u)) != 0u && (material_flags() & (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE)) == (MATERIAL_FLAG_VERTEX_LIT | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_OPAQUE_STAGE) && (material_flags() & (MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP | MATERIAL_FLAG_HAS_LIGHTMAP)) == 0u && (material_flags_w() & MATERIAL_FLAG_INLINE_BAKED_RECEIVER_EXCLUSION) == 0u && input.shell_kind == 0u;
    // Live: the composed page holds the traced map lamps and nothing else.
    let realtime_lamps = fully_realtime && !cached_vertex && baked_local_receiver(input);
    float3 unshadowed = (float3)0;
    if (fully_realtime) {
        
        
        
// @djk-relight-private realtime_ambient
// @djk-relight-public
        unshadowed = lighting_settings.map_ambient.rgb;
        if (cached_vertex) { unshadowed += lightmap; }
        else if (lightmapped_shadow_receiver(input)) { unshadowed += realtime_bsp_sky(input.lightmap_uv); }
// @djk-relight-end
        if (realtime_lamps) { unshadowed += max(lightmap, float3(0.0)); }
    } else if (cached_vertex) {
        unshadowed = lightmap;
    } else if (static_receiver) {
        unshadowed = shade_composed_sun(lightmap, flux, input);
    } else {
// @djk-relight-private unshadowed_lightmap
// @djk-relight-public
        unshadowed = lightmap;
        if (!composed_lightmap_receiver(input)) {
            unshadowed = remove_baked_sun(lightmap, flux, input);
        }
// @djk-relight-end
    }
    if (static_receiver && (lighting_settings.baked_sun_debug_mode.w & (1u<<11u))!=0u) return unshadowed;
    if (ENABLE_WATER_DIRECT && lighting_settings.baked_sun_debug_mode.x == 0u && (!static_receiver || tw_static_unhooked)) {
        // A separated/realtime remainder is indirect; an unseparated lightmap is direct by policy.
        // The lightmap is only separated when remove_baked_sun took a sun out (removal strength)
        // or a runtime sun is added back below; with neither (vanilla lighting) the baked sun is
        // still in it and keeps the direct term (caustics, as an unhooked lightmap gets).
        let sun_taken_out = lighting_settings.baked_sun_direction_strength.w > 0.0
            || (ENABLE_RUNTIME_CELESTIAL && lighting_settings.runtime_sun_radiance.w >= 0.5);
        let separated = !static_receiver && (fully_realtime || (!cached_vertex && !composed_lightmap_receiver(input) && sun_taken_out));
        let water = separated ? twAmbient(input.world_position, input.world_normal) : twDirect(input.world_position, input.world_normal);
        unshadowed *= water;
        relit_sun_light *= water;
    }
    var remaining = unshadowed;
// @djk-relight-private local_light_policy
// @djk-relight-public
    if ((!fully_realtime || realtime_lamps) && !cached_vertex
        && (lighting_settings.baked_sun_debug_mode.w & 1u) != 0u) { remaining = shade_baked_local(unshadowed, input); }
// @djk-relight-end
    // Live: the map's _minlight is a floor under all its light, as Baked composes it.
    float3 lowest = remaining;
    if (fully_realtime) {
        float3 minlight = lighting_settings.map_minlight.rgb;
        if (ENABLE_TIDEWATER_LIGHTING && lighting_settings.baked_sun_debug_mode.x == 0u) {
            minlight *= twAmbient(input.world_position, input.world_normal);
        }
        lowest = max(remaining, minlight);
    }
    if ((static_receiver || (cached_vertex && (lighting_settings.baked_sun_debug_mode.w & (1u << 13u)) != 0u) || lighting_settings.baked_sun_debug_mode.x != 0u
        || (!ENABLE_RUNTIME_CELESTIAL || lighting_settings.runtime_sun_radiance.w < 0.5))) {
        return lowest;
    }
    let facing = max(dot(normalize(input.world_normal), normalize(lighting_settings.runtime_sun_direction.xyz)), 0.0);
    if ((facing <= 0.0 || all(lighting_settings.runtime_sun_radiance.rgb <= float3(0.0)))) { return lowest; }
// @djk-relight-private sun_visibility_policy
// @djk-relight-public
    var sun_receiver = input;
    sun_receiver.world_position = twShadow(input.world_position, input.world_normal, input.clip_position.xy);
    float3 visibility = sun_shadow_transmission(sun_receiver, input.world_normal);
// @djk-relight-end
    relit_sun_light = lighting_settings.runtime_sun_radiance.rgb * facing * visibility * twDirect(input.world_position, input.world_normal);
    return max(remaining + relit_sun_light, lowest);
}
