// WP05 composed source translation; no native compiler/reflection results yet.
// Origin: sky_weather.sky.shaders.milky_way.wgsl.downsample_main
// Original upstream licenses apply (vendor/blue-water-sea-and-sky/LICENSE and shader notices).
// Matrices: transposed Slang representation, row_major ABI; WGSL M*v = mul(v,M).
uint2 djk_dimensions(RWTexture2D<float4> tex) { uint w,h; tex.GetDimensions(w,h); return uint2(w,h); }
void djk_store(RWTexture2D<float4> tex, int2 coord, float4 val) { tex[coord] = val; }
uint2 djk_dimensions(Texture2D<float4> tex, uint lod = 0) { uint w,h, levels; tex.GetDimensions(lod,w,h,levels); return uint2(w,h); }
float4 djk_load(Texture2D<float4> tex, int2 coord, int lod) { return tex.Load(int3(coord,lod)); }

[[vk::binding(0, 0)]] [vk::image_format("rgba8")] RWTexture2D<float4> band;

[[vk::binding(1, 0)]] Texture2D<float4> finer;

[shader("compute")]
[numthreads(8, 8, 1)]
void downsample_main(uint3 id : SV_DispatchThreadID) {
    let size = djk_dimensions(band);
    if (id.x >= size.x || id.y >= size.y) {
        return;
    }
    let source = int2(djk_dimensions(finer)) - 1;
    let p = int2(id.xy) * 2;
    let a = djk_load(finer, min(p, source), 0);
    let b = djk_load(finer, min(p + int2(1, 0), source), 0);
    let c = djk_load(finer, min(p + int2(0, 1), source), 0);
    let d = djk_load(finer, min(p + int2(1, 1), source), 0);
    djk_store(band, int2(id.xy), (a + b + c + d) * 0.25);
}
