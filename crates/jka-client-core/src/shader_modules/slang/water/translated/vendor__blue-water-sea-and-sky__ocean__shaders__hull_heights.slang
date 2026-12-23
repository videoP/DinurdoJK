// WP04 translated source fragment: vendor/blue-water-sea-and-sky/ocean/shaders/hull_heights.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.





struct HullPatches {
    float4 patches[32];
    float4 count;
};[[vk::binding(0, 3)]] ConstantBuffer<HullPatches> hull_patches : register(b0, space3);
[[vk::binding(1, 3)]] [vk::image_format("r32f")] RWTexture2DArray<float> heights_out : register(u1, space3);

[shader("compute")]
[numthreads(8, 8, 1)]
void heights_main(uint3 id : SV_DispatchThreadID) {
    let slot = int(id.z);
    if (slot >= int(hull_patches.count.x)) {
        return;
    }
    let centre = hull_patches.patches[slot * 2];
    let reach = hull_patches.patches[slot * 2 + 1];
    let size = min(uint2(reach.zw), wp_dims(heights_out));
    if (id.x >= size.x || id.y >= size.y) {
        return;
    }
    let along = (float(id.x) / float(size.x - 1u) * 2.0 - 1.0) * reach.x;
    let across = (float(id.y) / float(size.y - 1u) * 2.0 - 1.0) * reach.y;
    let xz = centre.xy + centre.zw * along + float2(-centre.w, centre.z) * across;
    
    let height = drawn_height_at(xz, max(mesh_spacing(xz), 0.01)) + wake_height(xz);
    wp_store(heights_out, int2(id.xy), slot, float4(height, 0.0, 0.0, 1.0));
}


