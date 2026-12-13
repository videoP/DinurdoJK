


struct wp_naval_aerial_volume_AerialSample {
    float3 inscatter;
    float3 transmittance;
};float wp_naval_aerial_volume_aerial_slice_distance(float k) {
    return wp_naval_aerial_volume_AERIAL_NEAR * pow(wp_naval_aerial_volume_AERIAL_FAR / wp_naval_aerial_volume_AERIAL_NEAR, k / (wp_naval_aerial_volume_AERIAL_SLICES - 1.0));
}



float wp_naval_aerial_volume_aerial_slice_of(float distance) {
    let k = log(max(distance, wp_naval_aerial_volume_AERIAL_NEAR) / wp_naval_aerial_volume_AERIAL_NEAR) / log(wp_naval_aerial_volume_AERIAL_FAR / wp_naval_aerial_volume_AERIAL_NEAR) * (wp_naval_aerial_volume_AERIAL_SLICES - 1.0);
    return clamp(k, 0.0, wp_naval_aerial_volume_AERIAL_SLICES - 1.0);
}


float wp_naval_aerial_volume_aerial_near_share(float distance) {
    return clamp(distance / wp_naval_aerial_volume_AERIAL_NEAR, 0.0, 1.0);
}


wp_naval_aerial_volume_AerialSample wp_naval_aerial_volume_aerial_sample(Texture3D<float4> volume, SamplerState volume_sampler, float2 uv, float distance) {
    let at = clamp(uv, float2(0.0), float2(1.0));
    let k = wp_naval_aerial_volume_aerial_slice_of(distance);
    let layers = 2.0 * wp_naval_aerial_volume_AERIAL_SLICES;
    let share = wp_naval_aerial_volume_aerial_near_share(distance);
    var air: wp_naval_aerial_volume_AerialSample = (wp_naval_aerial_volume_AerialSample)0;
    air.inscatter = wp_sample_level(volume, volume_sampler, float3(at, (k + 0.5) / layers), 0.0).rgb * share;
    let opacity = wp_sample_level(volume, volume_sampler, float3(at, (wp_naval_aerial_volume_AERIAL_SLICES + k + 0.5) / layers), 0.0).rgb;
    air.transmittance = 1.0 - opacity * share;
    return air;
}



















[[vk::binding(6, 0)]] Texture3D<float4> wp_naval_aerial_aerial_volume : register(t6, space0);
[[vk::binding(7, 0)]] SamplerState wp_naval_aerial_aerial_sampler : register(s7, space0);


wp_naval_aerial_volume_AerialSample wp_naval_aerial_aerial_at(float3 world) {
    let clip = wp_naval_camera_world_to_clip(world);
    let ndc = clip.xy / max(clip.w, 1e-6);
    let uv = float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    return wp_naval_aerial_volume_aerial_sample(wp_naval_aerial_aerial_volume, wp_naval_aerial_aerial_sampler, uv, distance(world, wp_naval_camera_camera.position));
}


float3 wp_naval_aerial_aerial_apply(float3 color, float3 world) {
    let air = wp_naval_aerial_aerial_at(world);
    return color * air.transmittance + air.inscatter;
}



float3 wp_naval_aerial_aerial_apply_additive(float3 color, float3 world) {
    return color * wp_naval_aerial_aerial_at(world).transmittance;
}
