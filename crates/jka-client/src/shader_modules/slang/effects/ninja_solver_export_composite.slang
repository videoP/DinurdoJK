// WP06: runtime-composed source candidate: ninja_solver_export_composite
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
float2 ninja_unit(uint2 index, uint2 dimensions) {
    return (float2(index) + float2(0.5)) / float2(dimensions);
}

int2 ninja_unit_to_index(float2 unit, uint2 dimensions) {
    return int2(round(unit * float2(dimensions) - float2(0.5)));
}

float sat(float x) { return clamp(x, 0.0, 1.0); }
float ninja_edge(float2 uv, float width, float exponent, bool one_bit) {
    let k = 1.0 / max(width, 0.001);
    let p = abs(2.0 * k * uv - float2(k));
    let q = sat(k - 0.01 - max(p.x, p.y));
    if ((one_bit)) { return djk_select(1.0, 0.0, q < 1.0); }
    return pow(q, max(exponent, 0.01));
}
float4 ninja_translucent(float4 source, float4 dest, float exponent) {

    let k = djk_select(pow(source.a, exponent), 1.0, exponent == 0.0);
    return float4(source.rgb * source.a + dest.rgb * (1.0 - k), max(source.a, dest.a));
}

float hlsl_clamp(float x, float lo, float hi) { return min(max(x, lo), hi); }

struct Params {
    float4 density;
    float4 height;
};
[[vk::binding(0, 0)]] ConstantBuffer<Params> p : register(b0, space0);
[[vk::binding(1, 0)]] Texture2D<float4> composite_grid : register(t1, space0);
[[vk::image_format("rgba16f")]] [[vk::binding(2, 0)]] RWTexture2D<float4> destination : register(u2, space0);
[shader("compute")]
[numthreads(8,8,1)]
void export_composite(uint3 id : SV_DispatchThreadID) {
    let size=djk_dimensions(destination);
    if ((any(id.xy>=size))) { return; }
    let u=ninja_unit(id.xy,size);
    let v=composite_grid.Load(int3(ninja_unit_to_index(u,djk_dimensions(composite_grid)), 0));
    let q=pow(v.z,p.density.x);
    let e=ninja_edge(u,0.1,1.0,false);
    var b=djk_select(q,1.0-q,p.density.y!=0.0);
    if ((p.height.x!=0.0 && p.height.y>1.0)) { b+=1.0-sat(ninja_edge(u,0.0,1.0,true)); }
    let a=max(0.01,djk_select(v.a*e*ninja_edge(u,p.density.w,1.0,false),1.0-q,p.density.z!=0.0));
    destination[int2(id.xy)] = float4(v.xy*e,b,a);
}
