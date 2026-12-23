// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.renderer.environment.blue_water_scene.wgsl.vertex
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
typedef float2 DjkArray_float2_3[3];
#include "djk_shared/helpers__make_DjkArray_float2_3_290ce3aba676.slang"

[shader("vertex")]
float4 vertex(uint i : SV_VertexID) : SV_Position {
 let p=make_DjkArray_float2_3(float2(-1.,-1.),float2(3.,-1.),float2(-1.,3.));return float4(p[i],0.,1.);
}
