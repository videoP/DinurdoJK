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


