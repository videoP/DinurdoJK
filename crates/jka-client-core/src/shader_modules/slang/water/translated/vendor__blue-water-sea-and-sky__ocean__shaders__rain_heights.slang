// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/rain_heights.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.




struct RainPatch {
    float4 centre;
};[[vk::binding(0, 3)]] ConstantBuffer<RainPatch> rain_patch : register(b0, space3);
[[vk::binding(1, 3)]] [vk::image_format("rgba16f")] RWTexture2D<float4> heights_out : register(u1, space3);

[shader("compute")]
[numthreads(8, 8, 1)]
void rain_heights_main(uint3 id : SV_DispatchThreadID) {
    let texels = uint(rain_patch.centre.w);
    if (id.x >= texels || id.y >= texels) {
        return;
    }
    let span = rain_patch.centre.z;
    let held = (float2(id.xy) + 0.5) * (span / float(texels));
    let xz = rain_patch.centre.xy + (frac((held - rain_patch.centre.xy) / span + 0.5) - 0.5) * span;
    wp_store(heights_out, int2(id.xy), float4(height_at(xz) + wake_height(xz), 0.0, 0.0, 1.0));
}


