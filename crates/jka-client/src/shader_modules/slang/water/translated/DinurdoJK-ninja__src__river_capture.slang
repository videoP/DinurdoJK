// WP04 translated source fragment: DinurdoJK-ninja/src/river_capture.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.









struct CaptureParams {
    uint4 hydraulic;
    float4 velocity;
};[[vk::binding(0, 0)]] ConstantBuffer<CaptureParams> cp : register(b0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> state : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> solid_or_dry : register(t2, space0);
[[vk::binding(3, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> capture : register(u3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> capture_mask : register(u4, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void capture_river(uint3 id : SV_DispatchThreadID) {
    let size = wp_dims(capture);
    if (any(id.xy >= size)) { return; }
    let u = ninja_unit(id.xy, size);
    let cells = int2(cp.hydraulic.xy);
    let cell = clamp(ninja_unit_to_index(u, cp.hydraulic.xy), int2(0), cells - int2(1));
    let height = wp_load(state, cell, 0, 0).x;
    let velocity = float2(wp_load(state, cell, 2, 0).x, wp_load(state, cell, 3, 0).x);
    let open = 1.0 - clamp(wp_load(solid_or_dry, cell, 0).x, 0.0, 1.0);
    let depth = wp_load(state, cell, 1, 0).x;
    let activity = ninja_river_activity(length(velocity), cp.velocity.y, cp.velocity.z) * open;
    let forcing = ninja_spline_source(velocity, cp.velocity.x, activity);
    wp_store(capture, int2(id.xy), float4(forcing, height, 0.0));
    
    
    wp_store(capture_mask, int2(id.xy), float4(open, depth, 0.0, activity));
}


