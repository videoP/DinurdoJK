// WP04 translated source fragment: DinurdoJK-ninja/src/export_pressure.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.

struct Params {
    float4 scale;
};[[vk::binding(0, 0)]] ConstantBuffer<Params> p : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> pressure_grid : register(t1, space0);
[shader("vertex")]
float4 fullscreen(uint i : SV_VertexID) : SV_Position {
    let uv=float2(float((i<<1u)&2u),float(i&2u));
    return float4(uv*2.0-float2(1.0),0.0,1.0);
}
[shader("fragment")]
[[vk::location(0)]] float4 export_pressure(float4 pos : SV_Position) : SV_Target0 {
    let size=wp_dims(pressure_grid);
    let u=ninja_unit(uint2(pos.xy),size)*p.scale.x;
    return float4(wp_load(pressure_grid, ninja_unit_to_index(u,size), 0).xy,0.0,1.0);
}


