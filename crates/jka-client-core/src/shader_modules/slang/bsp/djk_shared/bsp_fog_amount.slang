

float4 legacy_fog_color_amount(float3 world_position) {
let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let drawfog_mode = legacy_fog.values.w;
    let fog_color = djk_select(
        asfloat(legacy_fog.local_fog_count.yzw),
        legacy_authored_fog_color(surface_fog.color_depth.rgb),
        has_map_fog
    );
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

    var amount = 0.0;
    if ((has_map_fog)) {
        if ((surface_fog.flags.x > 0.5)) {
            if ((drawfog_mode >= 1.5)) {
                
                
                
                let scaled = forward_normalized * authored_scale;
                amount = clamp(1.0 - exp(-5.5412635 * scaled * scaled), 0.0, 1.0);
            } else {
                
                
                amount = openjk_global_fog_alpha(forward_normalized * authored_scale);
            }
        } else {
            
            
            amount = sqrt(clamp(local_normalized * authored_scale, 0.0, 1.0));
        }
    } else {
        amount = clamp(
            1.0 - exp(-radial_normalized * legacy_fog.values.y * 0.26),
            0.0,
            1.0
        );
    }
    return float4(fog_color, amount);
}
