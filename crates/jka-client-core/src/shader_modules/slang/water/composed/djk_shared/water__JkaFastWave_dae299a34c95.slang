




struct JkaFastWave {
    float3 normal;
    float foam;
    float variance;
    float jacobian;
    float raw_jacobian;
};JkaFastWave jka_fast_wave_grad(float2 xz, float calm, float2 dx, float2 dy, float fft_detail) {
    let footprint = max(min(length(dx), length(dy)), max(length(dx), length(dy)) / ANISOTROPY);
    let coast = wp_naval_ocean_waves_shore_at(xz);
    
    
    
    let span = max(length(dx), length(dy));
    
    
    let fine_share = 1.0 - smoothstep(0.12, 0.7, span);
    var gust = 1.0;
    if (fine_share > 0.001) {
        gust = lerp(1.0, gust_gain(xz, span), fine_share);
    }
    var slope = float2(0.0);
    var strain = float3(0.0);
    var foam = 0.0;
    var variance = wp_naval_ocean_waves_waves.tail.x;
    for (var i = 0; i < CASCADES; i++) {
        let level = log2(max(footprint * wp_naval_ocean_waves_waves.texels[i], 1e-6));
        let detail = (1.0 - smoothstep(wp_naval_ocean_waves_waves.info.x - 1.0, wp_naval_ocean_waves_waves.info.x, level))
            * clamp(fft_detail * float(CASCADES) - float(i), 0.0, 1.0);
        if (detail <= 0.0) {
            
            
            
            let kept = coast.scales[i];
            variance += wp_naval_ocean_waves_waves.slopes[i] * kept * kept * gust;
            continue;
        }
        let copies = wp_naval_ocean_waves_scatter(xz, i);
        
        
        let dr = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_derivatives, copies, i, dx / wp_naval_ocean_waves_waves.tile[i], dy / wp_naval_ocean_waves_waves.tile[i]);
        let er = wp_naval_ocean_waves_copies_grad(wp_naval_ocean_waves_field_extras, copies, i, dx / wp_naval_ocean_waves_waves.tile[i], dy / wp_naval_ocean_waves_waves.tile[i]);
        let kept = coast.scales[i];
        let d = wp_naval_ocean_waves_mix_zero(dr, copies) * kept;
        let e = wp_naval_ocean_waves_mix_mean(er, copies);
        let cross_strain = wp_naval_ocean_waves_mix_zero(er, copies).x * kept;
        
        
        slope += d.xy * detail * (1.0 - calm * wp_naval_ocean_waves_waves.slick_shares[i]) * sqrt(gust);
        strain += float3(d.zw, cross_strain) * detail;
        foam = max(foam, e.y * kept * kept * detail);
        
        
        
        var filtered = max(e.z - dot(d.xy, d.xy), 0.0);
        if (fine_share > 0.001) {
            filtered = lerp(filtered, wp_naval_ocean_waves_mix_variance(er, dr, copies), fine_share);
        }
        variance += lerp(wp_naval_ocean_waves_waves.slopes[i], filtered, detail) * kept * kept * gust;
    }
    
    
    
    
    
    if (fine_share > 0.001 && CASCADES > 1) {
        let finest = CASCADES - 1;
        let level = max(log2(max(footprint * wp_naval_ocean_waves_waves.tail.w, 1e-6)), 0.0);
        let shown = (1.0 - smoothstep(wp_naval_ocean_waves_waves.info.x - 1.0, wp_naval_ocean_waves_waves.info.x, level)) * fine_share;
        if (shown > 0.0) {
            let read = wp_sample_grad(wp_naval_ocean_waves_field_derivatives, wp_naval_ocean_waves_field_sampler, xz / wp_naval_ocean_waves_waves.tail.z + 0.5 / wp_naval_ocean_waves_waves.info.z, finest, dx / wp_naval_ocean_waves_waves.tail.z, dy / wp_naval_ocean_waves_waves.tail.z);
            let kept = coast.scales[finest];
            let still = (1.0 - calm) * sqrt(gust);
            slope += read.xy * shown * still * kept;
            let drawn = -max(1.0 - level / wp_naval_ocean_waves_waves.info.x, 0.0) * shown;
            variance += min(wp_naval_ocean_waves_waves.slopes[finest], wp_naval_ocean_waves_waves.tail.x) * drawn * (1.0 - calm) * gust * kept * kept;
        }
    }
    variance = max(variance, 0.0001);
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





float jka_glint_hash(int2 cell, uint salt) {
    var h = (asuint(cell.x) * 0x8da6b343u)
        ^ (asuint(cell.y) * 0xd8163841u) ^ (salt * 0xcb1ab31fu);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    h ^= h >> 16u;
    return (float(h >> 8u) + 0.5) / 16777216.0;
}

float jka_glint_cell(float2 xz, float size, float probability, float time) {
    let cell = int2(floor(xz / size));
    let clock = time * 2.5 + jka_glint_hash(cell, 17u);
    let slot = int(floor(clock));
    
    
    let a = select(jka_glint_hash(cell, asuint(slot) * 977u + 31u) < probability, 1.0, 0.0);
    let b = select(jka_glint_hash(cell, asuint(slot + 1) * 977u + 31u) < probability, 1.0, 0.0);
    return lerp(a, b, smoothstep(0.0, 1.0, frac(clock)));
}

float jka_cheap_glints(float2 xz, float pixel_area, float time) {
    
    
    
    let span = sqrt(max(pixel_area, 1e-10));
    let lod = log2(max(span, 0.0009765625));
    let size = exp2(floor(lod));
    let probability = clamp(0.10 + 0.014 * max(lod, 0.0), 0.10, 0.23);
    let a = jka_glint_cell(xz, size, probability, time);
    let b = jka_glint_cell(xz, size * 2.0, probability, time);
    let draw = lerp(a, b, smoothstep(0.0, 1.0, frac(lod)));
    
    
    
    
    let strength = 0.26 / (1.0 + 0.30 * span);
    return 1.0 + strength * (draw / probability - 1.0);
}



float3 jka_fast_sun(float3 up, float3 view, float3 light, float3 radiance, float alpha) {
    let half_vector = normalize(light + view + float3(0.0, 1e-6, 0.0));
    let nv = max(dot(up, view), 0.00002);
    let nl = max(dot(up, light), 0.00002);
    let nh = max(dot(up, half_vector), 0.0);
    let a2 = alpha * alpha;
    let denominator = nh * nh * (a2 - 1.0) + 1.0;
    let distribution = a2 / max(3.14159265359 * denominator * denominator, 1e-6);
    let visibility = 2.0 * nl / max(nl * sqrt(a2 + (1.0 - a2) * nv * nv)
        + nv * sqrt(a2 + (1.0 - a2) * nl * nl), 1e-5);
    let fresnel = 0.02 + 0.98 * pow(1.0 - nv, 5.0);
    
    
    return radiance * (fresnel * distribution * visibility * 0.25 * nv / (nv + 0.025));
}
