// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/mips.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.





[[vk::binding(0, 0)]] Texture2DArray<float4> source_displacement : register(t0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> source_derivatives : register(t1, space0);
[[vk::binding(2, 0)]] Texture2DArray<float4> source_extras : register(t2, space0);
[[vk::binding(3, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> displacement : register(u3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> derivatives : register(u4, space0);
[[vk::binding(5, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> extras : register(u5, space0);

float4 box(Texture2DArray<float4> source, int2 at, int layer) {
    return (wp_load(source, at, layer, 0) + wp_load(source, at + int2(1, 0), layer, 0)
        + wp_load(source, at + int2(0, 1), layer, 0) + wp_load(source, at + int2(1, 1), layer, 0)) * 0.25;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void downsample(uint3 id : SV_DispatchThreadID) {
    let size = int2(wp_dims(displacement));
    let pixel = int2(id.xy);
    let layer = int(id.z);
    if (pixel.x >= size.x || pixel.y >= size.y || layer >= int(wp_layers(displacement))) {
        return;
    }
    let at = pixel * 2;
    wp_store(displacement, pixel, layer, box(source_displacement, at, layer));
    wp_store(derivatives, pixel, layer, box(source_derivatives, at, layer));
    wp_store(extras, pixel, layer, box(source_extras, at, layer));
}


