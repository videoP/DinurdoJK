// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/underwater_probe.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct ProbeParams {
    float4x4 inverse_projection;
    float4x4 camera_world;
    float4 camera;
};[[vk::binding(0, 3)]] ConstantBuffer<ProbeParams> probe : register(b0, space3);
[[vk::binding(1, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> probe_out : register(u1, space3);



[shader("compute")]
[numthreads(8, 8, 1)]
void probe_main(uint3 id : SV_DispatchThreadID) {
    let size = wp_dims(probe_out);
    if (id.x >= size.x || id.y >= size.y) {
        return;
    }
    if (probe.camera.w <= 0.0) {
        wp_store(probe_out, id.xy, float4(-1.0, -1.0, 0.0, 1.0));
        return;
    }
    let uv = (float2(id.xy) + 0.5) / float2(size);
    let ray = screen_ray(uv, probe.inverse_projection, probe.camera_world, probe.camera.w);
    let depth = height_at(ray.start.xz) + wake_height(ray.start.xz) - ray.start.y;
    let eye = probe.camera.xyz;
    wp_store(probe_out, id.xy, float4(depth, height_at(eye.xz) - eye.y, 0.0, 1.0));
}



