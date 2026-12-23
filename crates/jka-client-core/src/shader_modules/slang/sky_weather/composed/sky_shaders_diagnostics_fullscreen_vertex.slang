// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.diagnostics.wgsl.fullscreen_vertex
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


struct VertexOut {
    float4 position : SV_Position;
};
VertexOut make_VertexOut(float4 a0) { VertexOut result; result.position = a0; return result; }

[shader("vertex")]
VertexOut fullscreen_vertex(uint index : SV_VertexID) {
    let clip = float2(select(index == 1u, 3.0, -1.0), select(index == 2u, 3.0, -1.0));
    return make_VertexOut(float4(clip, 0.0, 1.0));
}
