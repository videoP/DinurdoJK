// WP04 source candidate. Reference: crates/jka-client-core/src/ocean_lod_snapshot.wgsl
// Preserve physical Vulkan bindings; DXIL register assignment is provisional until WGPU root-signature reflection.
// Not compiler- or runtime-validated. Original WGSL remains authoritative.
[[vk::binding(0, 0)]] Texture2DArray<float4> fft_displacement : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState fft_sampler : register(s1, space0);
[[vk::binding(2, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> snapshot : register(u2, space0);

uint3 dims_snapshot() { uint w,h,l; snapshot.GetDimensions(w,h,l); return uint3(w,h,l); }

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 gid : SV_DispatchThreadID) {
    let extent=dims_snapshot().xy;
    if (gid.x >= extent.x || gid.y >= extent.y || gid.z >= 3u) {return;}
    let uv=(float2(gid.xy)+float2(0.5))/float2(extent);
    let displaced=fft_displacement.SampleLevel(fft_sampler, float3(uv, float(int(gid.z))), 0.0);
    snapshot[int3(int2(gid.xy), int(gid.z))] = displaced;
}
