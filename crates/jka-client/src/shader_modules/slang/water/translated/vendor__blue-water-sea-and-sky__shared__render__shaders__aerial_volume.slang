// WP04 translated source fragment: vendor/blue-water-sea-and-sky/shared/render/shaders/aerial_volume.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


static const float AERIAL_SLICES = 32.0;
static const float AERIAL_NEAR = 20.0;
static const float AERIAL_FAR = 450000.0;



struct AerialSample {
    float3 inscatter;
    float3 transmittance;
};float aerial_slice_distance(float k) {
    return AERIAL_NEAR * pow(AERIAL_FAR / AERIAL_NEAR, k / (AERIAL_SLICES - 1.0));
}



float aerial_slice_of(float distance) {
    let k = log(max(distance, AERIAL_NEAR) / AERIAL_NEAR) / log(AERIAL_FAR / AERIAL_NEAR) * (AERIAL_SLICES - 1.0);
    return clamp(k, 0.0, AERIAL_SLICES - 1.0);
}


float aerial_near_share(float distance) {
    return clamp(distance / AERIAL_NEAR, 0.0, 1.0);
}


AerialSample aerial_sample(Texture3D<float4> volume, SamplerState volume_sampler, float2 uv, float distance) {
    let at = clamp(uv, float2(0.0), float2(1.0));
    let k = aerial_slice_of(distance);
    let layers = 2.0 * AERIAL_SLICES;
    let share = aerial_near_share(distance);
    var air: AerialSample = (AerialSample)0;
    air.inscatter = wp_sample_level(volume, volume_sampler, float3(at, (k + 0.5) / layers), 0.0).rgb * share;
    let opacity = wp_sample_level(volume, volume_sampler, float3(at, (AERIAL_SLICES + k + 0.5) / layers), 0.0).rgb;
    air.transmittance = 1.0 - opacity * share;
    return air;
}


