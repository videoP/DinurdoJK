// Live surfel lightmap atlas, second pass: gathered -> displayed irradiance.
// Neighbouring luxels read different sets of surfels, whose estimates differ
// by their own sampling noise; Wicked removes that pattern with a screen-space
// denoiser (surfel_denoiseCS.hlsl), which a lightmap-space receiver has no
// equivalent of. Average luxels of one surface only (atlas.rs filter_mask),
// skipping those without a value, so luxels no surfel covers and luxels inside
// solid take their surface neighbours' light instead of black.
struct Luxel { float4 position_page; float4 normal_xy; };
struct Window { uint start; uint count; uint total; uint hold; };
[[vk::binding(0, 0)]] StructuredBuffer<Luxel> luxels : register(t0, space0);
[[vk::binding(1, 0)]] ConstantBuffer<Window> window : register(b1, space0);
[[vk::binding(2, 0)]] StructuredBuffer<uint> taps : register(t2, space0);
[[vk::binding(3, 0)]] Texture2DArray<float4> gathered : register(t3, space0);
[[vk::binding(4, 0)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> displayed : register(u4, space0);

[shader("compute")]
[numthreads(64, 1, 1)]
void atlas_filter(uint3 id : SV_DispatchThreadID) {
    if (id.x >= window.count) return;
    uint index = window.start + id.x;
    Luxel luxel = luxels[index];
    uint xy = asuint(luxel.normal_xy.w);
    int3 at = int3(int(xy & 65535u), int(xy >> 16u), int(asuint(luxel.position_page.w)));
    float4 value = gathered.Load(int4(at, 0));
    float4 sum = value.a > 0.0 ? float4(value.rgb, 1.0) : float4(0.0, 0.0, 0.0, 0.0);
    uint mask = taps[index];
    // The surfel atlas gathers every luxel and filters wider (every second
    // luxel); live_transport.rs gathers every second one and fills the rest.
    int spacing = window.hold >= 2u ? 1 : 2;
    for (int y = -2; y <= 2; y++) {
        for (int x = -2; x <= 2; x++) {
            if (((mask >> uint((y + 2) * 5 + x + 2)) & 1u) == 0u) continue;
            value = gathered.Load(int4(at + int3(spacing * x, spacing * y, 0), 0));
            if (value.a <= 0.0) continue;
            sum += float4(value.rgb, 1.0) * exp(-0.32 * float(x * x + y * y));
        }
    }
    displayed[at] = sum.a > 0.0 ? float4(sum.rgb / sum.a, 1.0) : float4(0.0, 0.0, 0.0, 0.0);
}
