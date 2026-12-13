




float3 ocean_indirect_lighting(VertexOut input, float3 n, float3 albedo) {
var indirect = albedo * ocean.sky_ambient.rgb * 0.68;

    
    
    
    if ((ENABLE_IRRADIANCE_VOLUME && irradiance_volume_info.volume_enabled_pad.x > 0.5)) {
        let probe = bevy_irradiance_volume_light(input.world_position, n);
        if ((probe.weight > 0.0)) {
            indirect = probe.irradiance * albedo;
        }
    }

    return indirect;
}
