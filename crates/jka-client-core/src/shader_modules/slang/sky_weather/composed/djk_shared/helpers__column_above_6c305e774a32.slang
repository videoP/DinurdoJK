
ColumnAbove column_above(float2 uv, float height, float mip_level) {
    let texel = local_weather.SampleLevel(repeat_sampler, uv, mip_level);
    let local = pow(mul(clouds.channels, texel), clouds.weather_exponents);
    let filtered = lerp(local, float4(1.0), clouds.coverage_filter_widths);
    let bottom = max(float4(height), clouds.min_layer_heights);
    let top = clouds.max_layer_heights;
    let extent = max(top - bottom, float4(0.0));
    var density = float4(0.0);
    for (var i = 0; i < 2; i++) {
        let at = bottom + extent * (0.25 + 0.5 * float(i));
        let fraction = remap_clamped4(at, clouds.min_layer_heights, clouds.max_layer_heights);
        let factor = 1.0 - clouds.layer_coverages * shape_altering(fraction, clouds.shape_altering_biases);
        let weather = remap_clamped4(filtered, factor, factor + clouds.coverage_filter_widths);
        density += 0.5 * saturate4(weather * clouds.density_scales * layer_density(fraction));
    }
    let extinction = density * SHAPE_FILL * (clouds.medium.x + clouds.medium.y);
    let closure = select(extent > float4(0.0), clouds.layer_slabs, float4(0.0));
    return make_ColumnAbove(dot(extinction, extent), max(max(closure.x, closure.y), max(closure.z, closure.w)));
}
