

BevyIrradianceVolumeSample bevy_irradiance_volume_light(float3 world_position, float3 N) {
BevyIrradianceVolumeSample result = (BevyIrradianceVolumeSample)0;
    result.irradiance = float3(0.0);
    result.weight = 0.0;
    if ((!ENABLE_IRRADIANCE_VOLUME || irradiance_volume_info.volume_enabled_pad.x < 0.5)) {
        return result;
    }

    
    
    let probe_space_pos = (mul(float4(world_position, 1.0), irradiance_volume_info.light_from_world)).xyz;
    let falloff = max(irradiance_volume_info.falloff_intensity.xyz, float3(0.0001));
    let axis_weights = clamp(
        (float3(1.0) - 2.0 * abs(probe_space_pos)) / (2.0 * falloff),
        float3(0.0),
        float3(1.0)
    );
    let weight = min(min(axis_weights.x, axis_weights.y), axis_weights.z);
    if ((weight == 0.0)) {
        return result;
    }

    
    
    let atlas_resolution = float3(textureDimensions(irradiance_volume));
    let resolution = atlas_resolution / float3(1.0, 2.0, 3.0);
    
    
    let stp = clamp(
        (probe_space_pos + float3(0.5)) * resolution,
        float3(0.5),
        resolution - float3(0.5)
    );
    let uvw = stp / atlas_resolution;
    let normal = normalize(N);
    let neg_offset = djk_select(float3(0.0), float3(0.5), normal < float3(0.0));
    let uvw_x = uvw + float3(0.0, neg_offset.x, 0.0);
    let uvw_y = uvw + float3(0.0, neg_offset.y, 1.0 / 3.0);
    let uvw_z = uvw + float3(0.0, neg_offset.z, 2.0 / 3.0);
    let rgb_x = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_x, 0.0).rgb;
    let rgb_y = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_y, 0.0).rgb;
    let rgb_z = textureSampleLevel(irradiance_volume, static_lightgrid_sampler, uvw_z, 0.0).rgb;
    let NN = normal * normal;

    
    
    
    
    let weighted = (rgb_x * NN.x + rgb_y * NN.y + rgb_z * NN.z)
        * irradiance_volume_info.falloff_intensity.w * weight;
    result.irradiance = weighted / weight;
    result.weight = weight;
    return result;
}



float3x3 rnm_frame(float3 n) {
let reference = djk_select(float3(0.0, 0.0, 1.0), float3(1.0, 0.0, 0.0), abs(n.z) > 0.9);
    let t = normalize(cross(reference, n));
    return float3x3(t, cross(n, t), n);
}
