// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.generated.native_scene_copy.fragment
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }

[[vk::binding(0, 0)]] Texture2D<float4> image;

[shader("fragment")]
float4 fragment(float4 p : SV_Position) : SV_Target0 {return djk_load(image,int2(p.xy),0);}
