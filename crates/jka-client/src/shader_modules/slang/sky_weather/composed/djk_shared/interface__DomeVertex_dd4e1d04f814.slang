// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.dome.wgsl.dome_vertex
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).


struct DomeVertex {
    float4 position : SV_Position;
    [[vk::location(0)]] float3 view_ray : TEXCOORD0;
};
