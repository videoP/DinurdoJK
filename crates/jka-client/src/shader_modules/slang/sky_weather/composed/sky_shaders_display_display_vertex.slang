// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.display.wgsl.display_vertex
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


[shader("vertex")]
float4 display_vertex(uint index : SV_VertexID) : SV_Position {
    let clip = float2(select(index == 1u, 3.0, -1.0), select(index == 2u, 3.0, -1.0));
    return float4(clip, 0.0, 1.0);
}
