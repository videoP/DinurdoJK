// WP04 translated source fragment: vendor/blue-water-sea-and-sky/shared/render/shaders/camera.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


struct Camera {
    float4x4 view;
    float4x4 projection;
    float4x4 view_projection;
    float4x4 inverse_view;
    float4x4 inverse_projection;
    float4x4 inverse_view_projection;
    float3 position;
    float time;
    float4 viewport;
    float near;
    float far;
    float tan_half_fov_y;
    float aspect;
    float dt;
    uint frame;
    float curvature;
    uint padding;
};[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);





float3 curved(float3 world) {
    let across = world.xz - camera.position.xz;
    return float3(world.x, world.y - camera.curvature * dot(across, across), world.z);
}

float4 world_to_clip(float3 world) {
    return mul(float4(curved(world), 1.0), camera.view_projection);
}



float2 ndc_from_pixel(float2 pixel) {
    let uv = pixel * camera.viewport.zw;
    return float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
}


float3 view_ray(float2 ndc) {
    let near_point = mul(float4(ndc, 1.0, 1.0), camera.inverse_view_projection);
    return normalize(near_point.xyz / near_point.w - camera.position);
}




float view_depth(float depth) {
    return camera.far * camera.near / (depth * (camera.far - camera.near) + camera.near);
}


