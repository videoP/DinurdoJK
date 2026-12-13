




struct JkaFastWave {
    float3 normal;
    float foam;
    float variance;
    float jacobian;
    float raw_jacobian;
};JkaFastWave jka_fast_wave_grad(float2 xz, float calm, float2 dx, float2 dy, float fft_detail) {
    let footprint = max(min(length(dx), length(dy)), max(length(dx), length(dy)) / ANISOTROPY);
    let coast = wp_naval_ocean_waves_shore_at(xz);
    var slope = float2(0.0);
    var strain = float3(0.0);
    var foam = 0.0;
    var variance = wp_naval_ocean_waves_waves.tail.x;
    for (var i = 0; i < CASCADES; i++) {
        let level = log2(max(footprint * wp_naval_ocean_waves_waves.texels[i], 1e-6));
        let detail = (1.0 - smoothstep(wp_naval_ocean_waves_waves.info.x - 1.0, wp_naval_ocean_waves_waves.info.x, level))
            * clamp(fft_detail * float(CASCADES) - float(i), 0.0, 1.0);
        let copies = wp_naval_ocean_waves_scatter(xz, i);
        
        
        let dr = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_derivatives, copies, i, dx / wp_naval_ocean_waves_waves.tile[i], dy / wp_naval_ocean_waves_waves.tile[i]);
        let er = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_extras, copies, i, dx / wp_naval_ocean_waves_waves.tile[i], dy / wp_naval_ocean_waves_waves.tile[i]);
        let kept = coast.scales[i];
        let d = wp_naval_ocean_waves_mix_zero(dr, copies) * kept;
        let e = wp_naval_ocean_waves_mix_mean(er, copies);
        let cross_strain = wp_naval_ocean_waves_mix_zero(er, copies).x * kept;
        slope += d.xy * detail * (1.0 - calm * wp_naval_ocean_waves_waves.slick_shares[i]);
        strain += float3(d.zw, cross_strain) * detail;
        foam = max(foam, e.y * kept * kept * detail);
        variance += lerp(wp_naval_ocean_waves_waves.slopes[i], max(e.z - dot(d.xy, d.xy), 0.0), detail) * kept * kept;
    }
    slope = slope * jka_hybrid.motion_mix.z + jka_hybrid_slope(xz);
    let raw_strain = strain * jka_hybrid.motion_mix.z + jka_hybrid_strain(xz);
    strain = raw_strain * jka_hybrid_crest_scale();
    var raw_jacobian = 1.0;
    if (jka_hybrid.breaker.x > 2.5) { raw_jacobian = jka_crest_jacobian(raw_strain); }
    let xx = 1.0 + strain.x;
    let zz = 1.0 + strain.y;
    let determinant = xx * zz - strain.z * strain.z;
    let normal = normalize(float3(-(zz * slope.x - strain.z * slope.y),
        determinant, -(xx * slope.y - strain.z * slope.x)) + float3(0.0, 1e-6, 0.0));
    return JkaFastWave(normal, foam / clamp(determinant, FOAM_JACOBIAN_MIN, FOAM_JACOBIAN_MAX), variance, determinant, raw_jacobian);
}
