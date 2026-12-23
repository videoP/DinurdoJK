// Reversed-Z furthest-depth HZB, as UE HZBReduce.usf: min keeps a conservative
// occluder at coarse mips. The first level covers 2x2 full-resolution pixels.

float textureLoad(DepthTexture2D tex, int2 p, int mip) { return tex.Load(int3(p, mip)); }
uint2 textureDimensions(DepthTexture2D tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }

[[vk::binding(0, 0)]] DepthTexture2D depth_in : register(t0, space0);

[[vk::binding(1, 0)]] Texture2D<float4> previous : register(t1, space0);

[[vk::binding(2, 0)]] [[vk::image_format("r32f")]] RWTexture2D<float> output : register(u2, space0);

[shader("compute")]
[numthreads(8, 8, 1)]
void first(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=textureDimensions(output))) {return;}
    if (any(id.xy*2u>=textureDimensions(depth_in))) {textureStore(output,id.xy,float4(0.0));return;}
    let hi=int2(textureDimensions(depth_in))-1;
    let p=int2(id.xy)*2;
    let d=min(min(textureLoad(depth_in,min(p,hi),0),textureLoad(depth_in,min(p+int2(1,0),hi),0)),
    min(textureLoad(depth_in,min(p+int2(0,1),hi),0),textureLoad(depth_in,min(p+int2(1,1),hi),0)));
    textureStore(output,id.xy,float4(d));
}

[shader("compute")]
[numthreads(8, 8, 1)]
void reduce(uint3 id : SV_DispatchThreadID) {
    if (any(id.xy>=textureDimensions(output))) {return;}
    let hi=int2(textureDimensions(previous))-1;
    let p=int2(id.xy)*2;
    let d=min(min(textureLoad(previous,min(p,hi),0).x,textureLoad(previous,min(p+int2(1,0),hi),0).x),
    min(textureLoad(previous,min(p+int2(0,1),hi),0).x,textureLoad(previous,min(p+int2(1,1),hi),0).x));
    textureStore(output,id.xy,float4(d));
}
