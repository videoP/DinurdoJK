
float4 detail_erosion(float4 wisp_bumps, float4 billow_bumps, float4 billowy) {
    let wisps = WISP_MEAN + (wisp_bumps - BUMP_MEAN) * CARVE_CONTRAST;
    let billows = BILLOW_MEAN + (BUMP_MEAN - billow_bumps) * CARVE_CONTRAST;
    return saturate4(lerp(wisps, billows, billowy));
}

float4 carve_detail(float4 density, float4 height_fraction, float3 at, float lod) {
    let noise = detail_volume.SampleLevel(repeat_sampler, at * clouds.repeats.z, lod);
    let depth = saturate4(density);

    let billowy = remap_clamped4(height_fraction, float4(0.2), float4(0.4));

    let erosion = detail_erosion(
        lerp(float4(noise.r), float4(noise.g), depth * 0.5),
        lerp(float4(noise.b), float4(noise.a), depth * 0.6),
        billowy) * clouds.shape_detail_amounts;
    return remap_clamped4(density * 2.0, erosion * 0.5, float4(1.0));
}
