// WP04 source candidate, offline assembled before translation.
// Private provider source/precision composition
#include "../translated/wp04_compat.slang"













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
    if (one_bit) { return select(q < 1.0, 0.0, 1.0); }
    return pow(q, max(exponent, 0.01));
}
float4 ninja_translucent(float4 source, float4 dest, float exponent) {
    
    
    let k = select(exponent == 0.0, 1.0, pow(source.a, exponent));
    return float4(source.rgb * source.a + dest.rgb * (1.0 - k), max(source.a, dest.a));
}


float hlsl_clamp(float x, float lo, float hi) { return min(max(x, lo), hi); }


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


