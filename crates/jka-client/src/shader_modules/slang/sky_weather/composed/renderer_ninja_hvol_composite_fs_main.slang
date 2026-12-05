// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.renderer.ninja_hvol_composite.wgsl.fs_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }

[[vk::binding(0, 0)]] Texture2D<float4> hv_radiance;

[[vk::binding(1, 0)]] SamplerState hv_upsample;

[shader("fragment")]
float4 fs_main(float4 position : SV_Position) : SV_Target0 {

    let size = int2(djk_dimensions(hv_radiance) * 2u);
    let pixel = int2(position.xy);
    var radiance = float4(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let coord = clamp(pixel + int2(x, y), int2(0), size - 1);
            let uv = min(float2(coord + 1), float2(size - 1)) / float2(size);
            let weight = float((2 - abs(x)) * (2 - abs(y)));
            radiance += hv_radiance.SampleLevel(hv_upsample, uv, 0.0) * weight;
        }
    }
    return radiance / 16.0;
}
