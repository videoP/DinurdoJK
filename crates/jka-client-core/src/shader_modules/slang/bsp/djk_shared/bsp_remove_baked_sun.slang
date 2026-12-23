

float3 remove_baked_sun(float3 lightmap, float flux, VertexOut input) {
if ((!ENABLE_BAKED_SUN_RELIGHT)) { return lightmap; }
    if (lighting_settings.baked_indirect_adjust.x <= 0.0 && lighting_settings.baked_sun_debug_mode.x == 0u) { return float3(0.0); }
    
    if ((lighting_settings.baked_sun_debug_mode.y != 0u && input.baked_sun_fit.z == 4.0 && input.shell_kind == 0u)) { return baked_indirect_tone(lightmap); }
    if ((input.baked_sun_fit.z == 4.0)) { return sample_authored_baked_sun(lightmap, input); }
    
    
    if (((lighting_settings.baked_sun_debug_mode.z & 16u) != 0u)) { return baked_indirect_tone(lightmap); }
    let strength = lighting_settings.baked_sun_direction_strength.w;
    var remaining = lightmap;
    let toward_old = normalize(lighting_settings.baked_sun_direction_strength.xyz);
    let old_facing = max(dot(normalize(input.world_normal), toward_old), 0.0);
    let fit_kind = uint(input.baked_sun_fit.z + 0.5);
    var visibility = djk_select(1.0, 0.0, fit_kind == 3u);
    let shadow_map_requested = lighting_settings.original_sun_shadow_params.x > 0.5;
    let shadow_map_ready = lighting_settings.original_sun_shadow_params.z > 0.5;
    if ((shadow_map_requested && fit_kind == 0u)) {
        
        
        visibility = 0.0;
        if ((shadow_map_ready)) {
            visibility = original_sun_visibility(input, input.world_normal);
        }
    }
    let sun_rgb = max(lighting_settings.baked_sun_radiance.rgb, float3(0.0)) * old_facing;
    let sun_y = baked_luminance(sun_rgb);
    let y = baked_luminance(lightmap);
    var removed_y = 0.0;
    if ((old_facing > 0.0 && sun_y > 0.00001 && visibility > 0.0 && strength > 0.0)) {
        
        
        
        
        
        
        let budget = y * lighting_settings.baked_indirect_adjust.w;
        let sun_unit = sun_rgb / sun_y;
        let channel_budget = min(
            min(lightmap.r / max(sun_unit.r, 0.001), lightmap.g / max(sun_unit.g, 0.001)),
            lightmap.b / max(sun_unit.b, 0.001));
        var energy = min(min(sun_y, budget), channel_budget);
        if ((fit_kind == 1u)) {
            
            
            
            energy = min(channel_budget, min(input.baked_sun_fit.y,
                max(y - input.baked_sun_fit.x, 0.0)));
        }
        removed_y = energy * strength * visibility;
        remaining = max(lightmap - sun_unit * removed_y, float3(0.0));
    }

    let debug_mode = lighting_settings.baked_sun_debug_mode.x;
    if ((debug_mode == 1u)) {
        
        
        let removed_fraction = clamp(removed_y / max(y, 0.001), 0.0, 1.0);
        return float3(removed_fraction, removed_fraction * 0.16, 0.0);
    }
    if ((debug_mode == 2u)) {
        if ((old_facing <= 0.0)) { return float3(0.02, 0.03, 0.12); }
        if ((!shadow_map_requested)) { return float3(1.0, 0.45, 0.02); }
        if ((shadow_map_requested && !shadow_map_ready)) { return float3(0.1, 0.2, 1.0); }
        var shown_visibility = visibility;
        if ((fit_kind == 1u)) {
            shown_visibility = clamp((y - input.baked_sun_fit.x) / max(input.baked_sun_fit.y, 0.001), 0.0, 1.0);
        }
        if ((shown_visibility <= 0.001)) { return float3(1.0, 0.03, 0.02); }
        return float3(0.02, shown_visibility, 0.03);
    }
    
    
    remaining = baked_indirect_tone(remaining);
    return remaining;
}
