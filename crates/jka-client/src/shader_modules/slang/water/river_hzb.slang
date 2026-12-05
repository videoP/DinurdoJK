// Reference: crates/jka-river/src/river_hzb.wgsl. Reverse-Z conservative min.
[[vk::binding(0, 0)]] Texture2D<float> depth_in : register(t0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> previous : register(t1, space0);
[[vk::binding(2, 0)]] [vk::image_format("r32f")] RWTexture2D<float> output_image : register(u2, space0);
[shader("compute")]
[numthreads(8, 8, 1)]
void first(uint3 id : SV_DispatchThreadID) {
    uint w,h; output_image.GetDimensions(w,h);
    if (any(id.xy >= uint2(w,h))) return;
    depth_in.GetDimensions(w,h);
    if (any(id.xy*2u >= uint2(w,h))) { output_image[id.xy] = 0.0; return; }
    let hi = int2(w,h)-1;
    let p = int2(id.xy)*2;
    let d = min(min(depth_in.Load(int3(min(p,hi),0)),depth_in.Load(int3(min(p+int2(1,0),hi),0))),
                min(depth_in.Load(int3(min(p+int2(0,1),hi),0)),depth_in.Load(int3(min(p+int2(1,1),hi),0))));
    output_image[id.xy] = d;
}
[shader("compute")]
[numthreads(8, 8, 1)]
void reduce(uint3 id : SV_DispatchThreadID) {
    uint w,h; output_image.GetDimensions(w,h);
    if (any(id.xy >= uint2(w,h))) return;
    previous.GetDimensions(w,h);
    let hi = int2(w,h)-1;
    let p = int2(id.xy)*2;
    let d = min(min(previous.Load(int3(min(p,hi),0)).x,previous.Load(int3(min(p+int2(1,0),hi),0)).x),
                min(previous.Load(int3(min(p+int2(0,1),hi),0)).x,previous.Load(int3(min(p+int2(1,1),hi),0)).x));
    output_image[id.xy] = d;
}
