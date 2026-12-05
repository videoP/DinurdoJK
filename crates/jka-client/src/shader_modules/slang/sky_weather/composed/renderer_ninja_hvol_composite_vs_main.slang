// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.renderer.ninja_hvol_composite.wgsl.vs_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


[shader("vertex")]
float4 vs_main(uint index : SV_VertexID) : SV_Position {
    let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    return float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
}
