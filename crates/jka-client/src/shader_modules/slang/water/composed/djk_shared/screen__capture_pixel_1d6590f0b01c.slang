
OpticalSample capture_pixel(float4 p) {
    let pixel = int2(p.xy);
    let uv = p.xy / float2(wp_dims(scene_color));
    return capture_sample(
        uv,
        wp_load(scene_depth, pixel, 0),
        wp_load(scene_color, pixel, 0).rgb,
    );
}
