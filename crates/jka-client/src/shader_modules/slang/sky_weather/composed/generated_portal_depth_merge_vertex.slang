// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.generated.portal_depth_merge.vertex
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float2 DjkArray_float2_3[3];
DjkArray_float2_3 make_DjkArray_float2_3(float2 a0, float2 a1, float2 a2) { DjkArray_float2_3 result = {a0, a1, a2}; return result; }

[shader("vertex")]
float4 vertex(uint i : SV_VertexID) : SV_Position {
    let p = make_DjkArray_float2_3(float2(-1.0, -1.0), float2(3.0, -1.0), float2(-1.0, 3.0));
    return float4(p[i], 0.0, 1.0);
}
