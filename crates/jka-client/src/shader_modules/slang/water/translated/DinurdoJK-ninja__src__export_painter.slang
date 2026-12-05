// WP04 translated source fragment: DinurdoJK-ninja/src/export_painter.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.

struct Params {
    float4 painter;
    float4 height;
    float4 height_clamp;
};[[vk::binding(0, 0)]] ConstantBuffer<Params> p : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> painter : register(t1, space0);
[[vk::binding(2, 0)]] Texture2D<float4> bitmap : register(t2, space0);
[[vk::binding(3, 0)]] Texture2D<float4> capture : register(t3, space0);
[[vk::binding(4, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> destination : register(u4, space0);
[shader("compute")]
[numthreads(8, 8, 1)]
void export_painter(uint3 id : SV_DispatchThreadID) {
    let size=wp_dims(destination);
    if (any(id.xy>=size)) { return; }
    let u=ninja_unit(id.xy,size);
    var v=wp_load(painter, ninja_unit_to_index(u,wp_dims(painter)), 0).xyz;
    if (p.painter.z!=0.0) { v+=wp_load(bitmap, ninja_unit_to_index(u,wp_dims(bitmap)), 0).xyz*float3(1.0,1.0,5.0); }
    let d=v.z*ninja_edge(u,p.painter.x,0.5,false);
    var a=1.0;
    if (p.painter.w!=0.0) {
        let h=wp_load(capture, ninja_unit_to_index(u,wp_dims(capture)), 0).z;
        a=p.height.x*(h+select(p.height.w!=0.0, 0.0, p.height.z))+p.height.y;
        if (p.height_clamp.x!=0.0 && p.height_clamp.z==0.0 && ninja_edge(u,0.01,1.0,true)==0.0) {
            a=(p.height_clamp.y-select(p.height.w!=0.0, p.height.z, 0.0))*p.height.x;
        }
    }
    wp_store(destination, int2(id.xy), float4(v.xy,max(0.001,select(p.painter.y!=0.0, 1.0-d, d)),a));
}


