// WP06: port of renderer source listed in port.json, including referenced named WGSL sections.
// Candidate only; consult port.json for ABI and compiler status.
[[vk::binding(0, 0)]] Texture2D<float4> hv_radiance : register(t0, space0);
[[vk::binding(1, 0)]] SamplerState hv_upsample : register(s1, space0);

uint2 dimensions_hv_radiance() { uint w,h; hv_radiance.GetDimensions(w,h); return uint2(w,h); }

[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    return float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
}

[shader("fragment")]
float4 fs_main(float4 position : SV_Position) : SV_Target0 {

    let size = int2(dimensions_hv_radiance() * 2u);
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
