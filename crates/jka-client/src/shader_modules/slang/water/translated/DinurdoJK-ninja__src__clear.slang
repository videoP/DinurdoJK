// WP04 translated source fragment: DinurdoJK-ninja/src/clear.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.
[[vk::binding(3, 0)]] [vk::image_format(WP_NINJA_IMAGE_FORMAT)] RWTexture2D<float4> destination : register(u3, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void clear_grid(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy >= wp_dims(destination))) { return; }
    wp_store(destination, int2(id.xy), float4(0.0));
}


