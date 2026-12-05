// WP04 translated source fragment: crates/jka-river/src/river_hzb.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.


[[vk::binding(0, 0)]] Texture2D<float> depth_in : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> previous : register(t1, space0);
[[vk::binding(2, 0)]] [vk::image_format("r32f")] RWTexture2D<float> wp_output : register(u2, space0);
[shader("compute")]
[numthreads(8, 8, 1)]
void first(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=wp_dims(wp_output))) {return;}
    if (any(id.xy*2u>=wp_dims(depth_in))) {wp_store(wp_output, id.xy, float4(0.0));return;}
    let hi=int2(wp_dims(depth_in))-1;
    let p=int2(id.xy)*2;
    let d=min(min(wp_load(depth_in, min(p,hi), 0),wp_load(depth_in, min(p+int2(1,0),hi), 0)),
              min(wp_load(depth_in, min(p+int2(0,1),hi), 0),wp_load(depth_in, min(p+int2(1,1),hi), 0)));
    wp_store(wp_output, id.xy, float4(d));
}
[shader("compute")]
[numthreads(8, 8, 1)]
void reduce(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=wp_dims(wp_output))) {return;}
    let hi=int2(wp_dims(previous))-1;
    let p=int2(id.xy)*2;
    let d=min(min(wp_load(previous, min(p,hi), 0).x,wp_load(previous, min(p+int2(1,0),hi), 0).x),
              min(wp_load(previous, min(p+int2(0,1),hi), 0).x,wp_load(previous, min(p+int2(1,1),hi), 0).x));
    wp_store(wp_output, id.xy, float4(d));
}


