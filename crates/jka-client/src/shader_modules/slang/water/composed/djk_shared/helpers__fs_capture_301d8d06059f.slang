[shader("fragment")]
Capture fs_capture(float4 p : SV_Position) {
    let wp_sample_value = capture_pixel(p);
    return Capture(wp_sample_value.color, wp_sample_value.depth);
}
struct CaptureReceiver {
    [[vk::location(0)]] float4 color : SV_Target0;
    [[vk::location(1)]] float depth : SV_Target1;
    [[vk::location(2)]] float4 receiver : SV_Target2;
};
[shader("fragment")]
CaptureReceiver fs_capture_receiver(float4 p : SV_Position) {
    let wp_sample_value = capture_pixel(p);
    return CaptureReceiver(wp_sample_value.color, wp_sample_value.depth, wp_sample_value.receiver);
}
[shader("fragment")]
[[vk::location(0)]] float fs_water_distance(float4 p : SV_Position) : SV_Target0 {
    return capture_pixel(p).water_distance / 40.0;
}
[shader("fragment")]
[[vk::location(0)]] float4 fs_glass_background(float4 p : SV_Position) : SV_Target0 {
    let wp_sample_value=capture_pixel(p);
    
    
    return float4(wp_sample_value.color.rgb,min(wp_sample_value.depth,60000.0));
}
