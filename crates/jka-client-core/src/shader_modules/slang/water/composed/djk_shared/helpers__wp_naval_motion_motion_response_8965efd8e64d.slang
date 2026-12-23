



[shader("fragment")]
[[vk::location(0)]] float4 motion(VertexOut wp_input) : SV_Target0 {
    return wp_naval_motion_motion_response(lerp(0.3, 1.0, smoothstep(0.0, 0.3, surface.weather.x)));
}
