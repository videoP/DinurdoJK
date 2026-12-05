// WP06: port of renderer source listed in port.json, including referenced named WGSL sections.
// Candidate only; consult port.json for ABI and compiler status.
[[vk::binding(0, 0)]] Texture2D<float4> tile : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState tile_sampler : register(s1, space0);
[[vk::image_format("rgba16f")]] [[vk::binding(2, 0)]] RWTexture2D<float4> snapshot : register(u2, space0);

uint2 dimensions_snapshot() { uint w,h; snapshot.GetDimensions(w,h); return uint2(w,h); }

[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 gid : SV_DispatchThreadID) {
    let extent = dimensions_snapshot();
    if (any(gid.xy >= extent)) { return; }
    let uv = (float2(gid.xy) + float2(0.5)) / float2(extent);
    snapshot[int2(gid.xy)] = tile.SampleLevel(tile_sampler, uv, 0.0);
}
