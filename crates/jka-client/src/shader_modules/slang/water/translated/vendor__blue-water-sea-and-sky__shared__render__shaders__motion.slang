// WP04 translated source fragment: vendor/blue-water-sea-and-sky/shared/render/shaders/motion.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



struct CameraMotion {
    float4x4 unjittered_view_projection;
    float4x4 previous_view_projection;
    float2 jitter;
    float2 padding;
};[[vk::binding(5, 0)]] ConstantBuffer<CameraMotion> camera_motion : register(b5, space0);

float4 surface_motion(float3 current_world, float3 previous_world, float response) {
    let now = mul(float4(current_world, 1.0), camera_motion.previous_view_projection);
    let before = mul(float4(previous_world, 1.0), camera_motion.previous_view_projection);
    return float4(now.xy / now.w - before.xy / before.w, response, 1.0);
}

float4 motion_response(float response) {
    return float4(0.0, 0.0, response, 0.0);
}


