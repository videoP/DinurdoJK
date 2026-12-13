












struct wp_naval_motion_CameraMotion {
    float4x4 unjittered_view_projection;
    float4x4 previous_view_projection;
    float2 jitter;
    float2 padding;
};[[vk::binding(5, 0)]] ConstantBuffer<wp_naval_motion_CameraMotion> wp_naval_motion_camera_motion : register(b5, space0);

float4 wp_naval_motion_surface_motion(float3 current_world, float3 previous_world, float response) {
    let now = mul(float4(current_world, 1.0), wp_naval_motion_camera_motion.previous_view_projection);
    let before = mul(float4(previous_world, 1.0), wp_naval_motion_camera_motion.previous_view_projection);
    return float4(now.xy / now.w - before.xy / before.w, response, 1.0);
}

float4 wp_naval_motion_motion_response(float response) {
    return float4(0.0, 0.0, response, 0.0);
}
