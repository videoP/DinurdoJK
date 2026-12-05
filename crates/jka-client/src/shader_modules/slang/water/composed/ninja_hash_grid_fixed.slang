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




struct Brush {
    float4 position;
    float4 previous;
    float4 velocity;
};struct HashStroke {
    Brush brush;
    float radius_unit;
    uint admitted;
    uint2 padding;
};struct HashParams {
    uint4 dimensions;
    uint4 counts;
    float4 factors;
};[[vk::binding(0, 0)]] ConstantBuffer<HashParams> hp : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<HashStroke> strokes : register(t1, space0);


[[vk::binding(2, 0)]] RWStructuredBuffer<Atomic<uint>> global_list : register(u2, space0);

[[vk::binding(3, 0)]] RWStructuredBuffer<uint> cell_list : register(u3, space0);



[[vk::binding(4, 0)]] StructuredBuffer<uint> contact_flags : register(t4, space0);

[shader("compute")]
[numthreads(64, 1, 1)]
void hash1(uint3 id : SV_DispatchThreadID) {
    if (id.x >= hp.counts.x || strokes[id.x].admitted == 0u) { return; }
    if (hp.counts.y != 0u && contact_flags[id.x] == 0u) { return; }
    
    let slot = (global_list[0]).add(1u);
    if (slot < hp.dimensions.z) {
        (global_list[1u+slot]).store(id.x);
    }
}




float source_segment_distance(float2 u, float2 a, float2 b) {
    let ua = u-a;
    let ba = b-a;
    let numerator=dot(ua,ba);
    let denominator=dot(ba,ba);
    var h=select(numerator>0.0, 1.0, 0.0);
    if (denominator!=0.0) { h=min(max(numerator/denominator,0.0),1.0); }
    return length(ua-ba*h);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void hash2(uint3 id : SV_DispatchThreadID) {
    let dims = hp.dimensions.xy;
    if (any(id.xy >= dims)) { return; }
    
    let u = (float2(id.xy)+float2(0.5))/float2(dims);
    let factor = float(max(dims.x,dims.y))/hp.factors.x;
    let base = (id.y*dims.x+id.x)*(1u+hp.dimensions.w);
    
    
    let count = min((global_list[0]).load(), hp.dimensions.z);
    var kept = 0u;
    for (var i=0u; i<count; i+=1u) {
        let idx = (global_list[1u+i]).load();
        let s = strokes[idx];
        let d = source_segment_distance(u,s.brush.position.xy,s.brush.previous.xy);
        
        
        let q = round((d-s.radius_unit)*factor)/factor;
        if (q < 2.0*s.radius_unit) {
            if (kept < hp.dimensions.w) {
                cell_list[base+1u+kept] = idx;
                kept += 1u;
            }
        }
    }
    cell_list[base] = kept;
}


