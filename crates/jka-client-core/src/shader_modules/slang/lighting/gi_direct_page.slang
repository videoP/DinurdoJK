// GI direct page adapter
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint4 textureLoad(Texture2D<uint4> tex, int2 p, int mip) { return tex.Load(int3(p, mip)); }
uint2 textureDimensions(Texture2D<uint4> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
uint2 textureDimensions(RWTexture2D<float4> tex) { uint w, h; tex.GetDimensions(w, h); return uint2(w, h); }
void textureStore(RWTexture2D<float4> tex, int2 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture2D<float> tex, int2 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<float2> tex, int2 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture2D<uint> tex, int2 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture2D<uint4> tex, int2 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float4> tex, int3 p, float4 v) { tex[p] = v; }
void textureStore(RWTexture3D<float> tex, int3 p, float4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<float2> tex, int3 p, float4 v) { tex[p] = v.xy; }
void textureStore(RWTexture3D<uint> tex, int3 p, uint4 v) { tex[p] = v.x; }
void textureStore(RWTexture3D<uint4> tex, int3 p, uint4 v) { tex[p] = v; }
void textureStore(RWTexture2DArray<float4> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v; }
void textureStore(RWTexture2DArray<float> tex, int2 p, int layer, float4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v.x; }
void textureStore(RWTexture2DArray<uint4> tex, int2 p, int layer, uint4 v) { tex[int3(p, layer)] = v; }

[[vk::binding(0, 0)]] ConstantBuffer<uint4> page : register(b0, space0);

[[vk::binding(1, 0)]] Texture2DArray<float4> lamps : register(t1, space0);

[[vk::binding(2, 0)]] Texture2D<float4> sun : register(t2, space0);

[[vk::binding(3, 0)]] Texture2D<uint4> valid_receiver : register(t3, space0);

[[vk::binding(4, 0)]] [[vk::image_format("rgba32f")]] RWTexture2D<float4> output_image : register(u4, space0);

[[vk::binding(5, 0)]] StructuredBuffer<uint> detail : register(t5, space0);

uint djk_length_detail() { uint n, stride; detail.GetDimensions(n,stride); return n; }

float3 luxel_mean(int2 p, float3 centre);


float3 luxel_mean(int2 p, float3 centre) {
if ((page.w==0u)) {return centre;}
    let entry=detail[8u+uint(p.y)*page.x+uint(p.x)];
    if ((entry==0u)) {return centre;}
    
    var mean=float3(0.0);
    for (var y=-1;y<=1;y++){for (var x=-1;x<=1;x++){
        let q=clamp(p+int2(x,y),int2(0),int2(page.xy)-1);
        let v=float3(textureLoad(lamps,q,0,0).r,textureLoad(lamps,q,1,0).r,textureLoad(lamps,q,2,0).r);
        mean+=max(v,float3(0.0))*(djk_select(0.125,0.75,x==0)*djk_select(0.125,0.75,y==0));
    }}
    let intervals=4u<<(entry>>30u);
    let corner=(entry&4095u)+((entry>>12u)&4095u)*4096u+4097u;
    var sum=float3(0.0);
    for (var y=0u;y<=intervals;y++){for (var x=0u;x<=intervals;x++){
        let w=djk_select(1.0,0.5,x==0u||x==intervals)*djk_select(1.0,0.5,y==0u||y==intervals);
        let v=detail[corner+y*4096u+x];
        sum+=w*(float3(float(v&255u),float((v>>8u)&255u),float((v>>16u)&255u))-128.0);
    }}
    let scale=float3(asfloat(detail[4]),asfloat(detail[5]),asfloat(detail[6]))/(127.0*float(intervals*intervals));
    return max(mean+sum*scale,float3(0.0));
}


[shader("compute")]
[numthreads(8, 8, 1)]
void pack_direct(uint3 id : SV_DispatchThreadID) {
if ((id.x>=page.x||id.y>page.y)) {return;}
    let at=int2(id.xy);
    if ((id.y==0u)) {if ((id.x==0u)) {textureStore(output_image,at,float4(float2(page.xy),float(page.z),1.0));}return;}
    let p=at-int2(0,1);
    var rgb=float3(-1.0);var flux=-1.0;
    if (((textureLoad(valid_receiver,p,0).r&0x80000000u)!=0u)) {
        if (((page.z&1u)!=0u)) {rgb=float3(textureLoad(lamps,p,0,0).r,textureLoad(lamps,p,1,0).r,textureLoad(lamps,p,2,0).r);rgb=luxel_mean(p,rgb);}
        if (((page.z&2u)!=0u)) {flux=textureLoad(sun,p,0).r;}
    }
    textureStore(output_image,at,float4(rgb,flux));
}
