
OpticalSample capture_pixel(float4 p) {
    let pixel = int2(p.xy);
    let uv = p.xy / float2(wp_dims(scene_color));
    let sample_count = wp_samples(scene_depth);
    let first_depth = wp_load(scene_depth, pixel, 0);
    var min_depth = first_depth;
    var max_depth = first_depth;
    for (var i = 1u; i < sample_count; i += 1u) {
        let d = wp_load(scene_depth, pixel, int(i));
        min_depth = min(min_depth, d);
        max_depth = max(max_depth, d);
    }
    
    
    
    if (max_depth - min_depth <= 0.00001) {
        return capture_sample(uv, first_depth, wp_load(scene_color, pixel, 0).rgb);
    }
    var wp_out: OpticalSample = (OpticalSample)0;
    wp_out.color = float4(0.0);
    wp_out.depth = 1000000.0;
    wp_out.water_distance = 0.0;
    wp_out.receiver = float4(0.0);
    for (var i = 0u; i < sample_count; i += 1u) {
        let wp_sample_value = capture_sample(
            uv,
            wp_load(scene_depth, pixel, int(i)),
            wp_load(scene_color, pixel, int(i)).rgb,
        );
        wp_out.color += wp_sample_value.color;
        wp_out.depth = min(wp_out.depth, wp_sample_value.depth);
        wp_out.water_distance = max(wp_out.water_distance, wp_sample_value.water_distance);
        wp_out.receiver += wp_sample_value.receiver;
    }
    wp_out.color = float4(wp_out.color.rgb / float(sample_count), 1.0);
    wp_out.receiver = float4(wp_out.receiver.rgb / float(sample_count), 1.0);
    return wp_out;
}
