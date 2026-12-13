




float jka_crest_scale_from_bounds(float4 bounds, float fft_mix, float analytic, float mode) {
    if (mode < 0.5) { return 1.0; }
    let band_bound = dot(bounds.xyz, float3(1.732051, 1.732051, 1.0));
    var bound = band_bound;
    var budget = 0.9;
    if (mode > 2.5) {
        bound = max(band_bound, bounds.w);
        
        
        
        if (fft_mix > 0.0 && bound <= 0.0) { return 0.00006103515625; }
    } else if (mode > 1.5) {
        if (bounds.w > 0.0) { bound = bounds.w; }
        budget = 1.15;
    }
    return min(1.0, budget / max(bound * fft_mix + analytic, 1e-5));
}
