    if ((map_has_authored_fog && !has_map_fog)) {
        return float4(0.0);
    }
    if ((!map_has_authored_fog && !has_override)) {
        return float4(0.0);
    }
    
    
    
    let geometry = surface_fog.flags.x < 0.5 || surface_fog.flags.w < 0.5;
    let legacy1_geometry = drawfog_mode < 1.5 && geometry;
    let legacy2_geometry = drawfog_mode >= 1.5
        && map_has_authored_fog
        && has_map_fog
        && geometry;
    let separate_pass = legacy1_geometry || legacy2_geometry;
    if ((!separate_pass)) {
        return float4(0.0);
    }
    return legacy_fog_color_amount(world_position);
}
