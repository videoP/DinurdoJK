// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.clouds.shaders.composite.wgsl.composite_vertex
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


struct CompositeVertex {
    float4 position : SV_Position;
};
CompositeVertex make_CompositeVertex(float4 a0) { CompositeVertex result; result.position = a0; return result; }

[shader("vertex")]
CompositeVertex composite_vertex(uint index : SV_VertexID) {
    let clip = float2(select(index == 1u, 3.0, -1.0), select(index == 2u, 3.0, -1.0));
    return make_CompositeVertex(float4(clip, 0.0, 1.0));
}
