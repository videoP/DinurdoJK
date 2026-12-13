

float4 apply_ocean_legacy_fog(float4 color, float3 world_position) {
let has_map_fog = surface_fog.color_depth.a > 0.0;
    let has_override = legacy_fog.values.y > 0.001;
    let map_has_authored_fog = legacy_fog.values.z > 0.5;
    let drawfog_mode = legacy_fog.values.w;
    if ((legacy_fog.values.x < 0.5 || drawfog_mode < 0.5)) {
        return color;
    }
    if ((map_has_authored_fog && !has_map_fog)) {
        return color;
    }
    if ((!map_has_authored_fog && !has_override)) {
        return color;
    }
    
    
    let fog = legacy_fog_color_amount(world_position);
    return float4(lerp(color.rgb, fog.rgb, fog.a), color.a);
}
