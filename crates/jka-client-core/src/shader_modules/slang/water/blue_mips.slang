// WP04 source candidate. Reference: vendor/blue-water-sea-and-sky/ocean/shaders/mips.wgsl
// Preserve physical Vulkan bindings; DXIL register assignment is provisional until WGPU root-signature reflection.
// Not compiler- or runtime-validated. Original WGSL remains authoritative.
[[vk::binding(0, 0)]] Texture2DArray<float4> source_displacement : register(t0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> source_derivatives : register(t1, space0);
[[vk::binding(2, 0)]] Texture2DArray<float4> source_extras : register(t2, space0);
[[vk::binding(3, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> displacement : register(u3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> derivatives : register(u4, space0);
[[vk::binding(5, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> extras : register(u5, space0);

uint3 dims_displacement() { uint w,h,l; displacement.GetDimensions(w,h,l); return uint3(w,h,l); }

float4 box(Texture2DArray<float4> source, int2 at, int layer) {
    return (source.Load(int4(at, layer, 0)) + source.Load(int4(at + int2(1, 0), layer, 0))
        + source.Load(int4(at + int2(0, 1), layer, 0)) + source.Load(int4(at + int2(1, 1), layer, 0))) * 0.25;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void downsample(uint3 id : SV_DispatchThreadID) {
    let size = int2(dims_displacement().xy);
    let pixel = int2(id.xy);
    let layer = int(id.z);
    if (pixel.x >= size.x || pixel.y >= size.y || layer >= int(dims_displacement().z)) {
        return;
    }
    let at = pixel * 2;
    displacement[int3(pixel, layer)] = box(source_displacement, at, layer);
    derivatives[int3(pixel, layer)] = box(source_derivatives, at, layer);
    extras[int3(pixel, layer)] = box(source_extras, at, layer);
}
