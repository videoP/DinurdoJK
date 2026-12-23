    if ((drawfog_mode < 1.5)) {
        return color;
    }
    
    
    
    
    
    if ((drawfog_mode >= 1.5 && map_has_authored_fog && has_map_fog)) {
        return color;
    }
    
    
    if ((map_has_authored_fog && !has_map_fog)) {
        return color;
    }
    if ((!map_has_authored_fog && !has_override)) {
        return color;
    }
    
    
    
    var fog_color = djk_select(
        asfloat(legacy_fog.local_fog_count.yzw),
        legacy_authored_fog_color(surface_fog.color_depth.rgb),
        has_map_fog
    );
    
    
    
    if ((surface_fog.flags.y > 1.5)) {
        fog_color = float3(1.0);
    } else if ((surface_fog.flags.y > 0.5)) {
        fog_color = float3(0.0);
    }
    let authored_depth = djk_select(1024.0, surface_fog.color_depth.a, has_map_fog);
    let radial_distance = distance(camera.camera_pos_time.xyz, world_position);
    let radial_normalized = radial_distance / max(authored_depth, 0.001);
    var local_normalized = radial_normalized;
    if ((has_map_fog && surface_fog.flags.x < 0.5)) {
        local_normalized = local_brush_fog_distance(world_position) / max(authored_depth, 0.001);
    }
    let camera_forward = normalize(camera.camera_forward.xyz);
    let forward_distance = max(
        dot(world_position - camera.camera_pos_time.xyz, camera_forward),
        0.0
    );
    let forward_normalized = forward_distance / max(authored_depth, 0.001);
    let authored_scale = djk_select(1.0, legacy_fog.values.y, has_override);
    
    
    let global_map_amount = 1.0 - exp(
        -5.5412635 * authored_scale * forward_normalized * forward_normalized
    );
    let local_map_amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
    let map_amount = djk_select(
        local_map_amount,
        clamp(global_map_amount, 0.0, 1.0),
        surface_fog.flags.x > 0.5
    );
    
    
    let manual_amount = 1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26);
    let amount = djk_select(
        clamp(manual_amount, 0.0, 1.0),
        map_amount,
        has_map_fog
    );
    return float4(lerp(color.rgb, fog_color, amount), color.a);
}
