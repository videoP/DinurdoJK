// WP04 translated source fragment: DinurdoJK-ninja/src/export_composite.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.

struct Params {
    float4 density;
    float4 height;
};[[vk::binding(0, 0)]] ConstantBuffer<Params> p : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> composite_grid : register(t1, space0);
[[vk::binding(2, 0)]] [vk::image_format("rgba16f")] RWTexture2D<float4> destination : register(u2, space0);
[shader("compute")]
[numthreads(8, 8, 1)]
void export_composite(uint3 id : SV_DispatchThreadID) {
    let size=wp_dims(destination);
    if (any(id.xy>=size)) { return; }
    let u=ninja_unit(id.xy,size);
    let v=wp_load(composite_grid, ninja_unit_to_index(u,wp_dims(composite_grid)), 0);
    let q=pow(v.z,p.density.x);
    let e=ninja_edge(u,0.1,1.0,false);
    var b=select(p.density.y!=0.0, 1.0-q, q);
    if (p.height.x!=0.0 && p.height.y>1.0) { b+=1.0-sat(ninja_edge(u,0.0,1.0,true)); }
    let a=max(0.01,select(p.density.z!=0.0, 1.0-q, v.a*e*ninja_edge(u,p.density.w,1.0,false)));
    wp_store(destination, int2(id.xy), float4(v.xy*e,b,a));
}


