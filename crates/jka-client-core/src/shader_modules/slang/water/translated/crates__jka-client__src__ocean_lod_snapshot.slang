// WP04 translated source fragment: crates/jka-client-core/src/ocean_lod_snapshot.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



[[vk::binding(0, 0)]] Texture2DArray<float4> fft_displacement : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState fft_sampler : register(s1, space0);
[[vk::binding(2, 0)]] [vk::image_format("rgba16f")] RWTexture2DArray<float4> snapshot : register(u2, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 gid : SV_DispatchThreadID) {
    let extent=wp_dims(snapshot);
    if (gid.x >= extent.x || gid.y >= extent.y || gid.z >= 3u) {return;}
    let uv=(float2(gid.xy)+float2(0.5))/float2(extent);
    let displaced=wp_sample_level(fft_displacement, fft_sampler, uv, int(gid.z), 0.0);
    wp_store(snapshot, int2(gid.xy), int(gid.z), displaced);
}


