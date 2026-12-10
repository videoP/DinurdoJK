struct Luxel { float4 position_page; float4 normal_xy; };
struct Window { uint start; uint count; uint2 pad; };
[[vk::binding(0,0)]] Texture2DArray<float4> a : register(t0);
[[vk::binding(1,0)]] Texture2DArray<float4> b : register(t1);
[[vk::binding(2,0)]] [[vk::image_format("rgba16f")]] RWTexture2DArray<float4> dst : register(u2);
[[vk::binding(3,0)]] StructuredBuffer<Luxel> records : register(t3);
[[vk::binding(4,0)]] ConstantBuffer<Window> window : register(b4);
void merge(int3 p) {
    float4 x=a.Load(int4(p,0)), y=b.Load(int4(p,0));
    dst[p]=float4(min(x.rgb+y.rgb,float3(65504.0)),max(x.a,y.a));
}
[numthreads(8,8,1)] void full(uint3 id : SV_DispatchThreadID) {
    uint w,h,l; dst.GetDimensions(w,h,l);
    if (id.x>=w || id.y>=h || id.z>=l) return;
    merge(int3(id));
}
[numthreads(64,1,1)] void incremental(uint3 id : SV_DispatchThreadID) {
    if (id.x>=window.count) return;
    Luxel rec=records[window.start+id.x]; uint xy=asuint(rec.normal_xy.w);
    merge(int3(xy&65535u,xy>>16u,asuint(rec.position_page.w)));
}
[[vk::binding(5,0)]] Texture3D<float4> volume_a : register(t5);
[[vk::binding(6,0)]] Texture3D<float4> volume_b : register(t6);
[[vk::binding(7,0)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> volume_dst : register(u7);
[numthreads(4,4,4)] void pack_volume(uint3 id : SV_DispatchThreadID) {
    uint w,h,d,levels; volume_a.GetDimensions(0,w,h,d,levels);
    if (any(id>=uint3(w,h,d))) return;
    volume_dst[id]=volume_a.Load(int4(id,0));
    volume_dst[id+uint3(w,0,0)]=volume_b.Load(int4(id,0));
}
[[vk::binding(8,0)]] [[vk::image_format("rgba16f")]] RWTexture3D<float4> clear_dst : register(u8);
[numthreads(4,4,4)] void clear_volume(uint3 id : SV_DispatchThreadID) {
    uint w,h,d; clear_dst.GetDimensions(w,h,d);
    if (any(id>=uint3(w,h,d))) return;
    clear_dst[id]=float4(0.0);
}
