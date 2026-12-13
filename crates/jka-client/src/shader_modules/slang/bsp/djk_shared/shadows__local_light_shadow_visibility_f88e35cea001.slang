

float local_light_shadow_visibility(PointLight light, float3 world_position, float3 receiver_normal) {
let stationary=sample_local_shadow_visibility(light,world_position,receiver_normal);
    if ((lighting_settings.baked_sun_debug_mode.w & 1u) == 0u) { return stationary; }
    return min(stationary,baked_local_moving_visibility(light,world_position,receiver_normal));
}


bool baked_local_moving_maybe(PointLight light, float3 position) {
if (!ENABLE_LOCAL_SHADOWS || (lighting_settings.baked_sun_debug_mode.w & 1u) == 0u || light.shadow.x < 0.5) { return false; }
    if (light.shape.x < 0.0) {
        let d=position-light.position_radius.xyz; let a=abs(d);
        var face=djk_select(1u,0u,d.x>=0.0);
        if (a.y>a.x && a.y>=a.z) { face=djk_select(3u,2u,d.y>=0.0); }
        if (a.z>a.x && a.z>a.y) { face=djk_select(5u,4u,d.z>=0.0); }
        let packed = uint(-light.shape.x - 1.0);
        if ((packed & (1u << face)) == 0u) { return false; }
        
        
        
        let octants = (packed >> 6u) & 255u;
        if (octants != 0u) {
            let octant = djk_select(0u, 1u, d.x >= 0.0)
                | djk_select(0u, 2u, d.y >= 0.0)
                | djk_select(0u, 4u, d.z >= 0.0);
            if ((octants & (1u << octant)) == 0u) { return false; }
        }
    }
    return true;
}
