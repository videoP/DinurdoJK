// WP06: runtime-composed source candidate: ninja_solver_hash
// Independent entry compilation; source ABI only, see port.json.
#include "composed_helpers.slang"
struct Brush {
    float4 position;
    float4 previous;
    float4 velocity;
};
struct HashStroke {
    Brush brush;
    float radius_unit;
    uint admitted;
    uint2 padding;
};
struct HashParams {
    uint4 dimensions;
    uint4 counts;
    float4 factors;
};
[[vk::binding(0, 0)]] ConstantBuffer<HashParams> hp : register(b0, space0);
[[vk::binding(1, 0)]] StructuredBuffer<HashStroke> strokes : register(t1, space0);

[[vk::binding(2, 0)]] RWStructuredBuffer<uint> global_list : register(u2, space0);

[[vk::binding(3, 0)]] RWStructuredBuffer<uint> cell_list : register(u3, space0);

[[vk::binding(4, 0)]] StructuredBuffer<uint> contact_flags : register(t4, space0);
uint djk_atomicLoad_global_list(uint i) { uint old; InterlockedOr(global_list[i],0u,old); return old; }
void djk_atomicStore_global_list(uint i,uint v) { uint old; InterlockedExchange(global_list[i],v,old); }
uint djk_atomicAdd_global_list(uint i,uint v) { uint old; InterlockedAdd(global_list[i],v,old); return old; }

[shader("compute")]
[numthreads(64,1,1)]
void hash1(uint3 id : SV_DispatchThreadID) {
    if ((id.x >= hp.counts.x || strokes[id.x].admitted == 0u)) { return; }
    if ((hp.counts.y != 0u && contact_flags[id.x] == 0u)) { return; }
    
    let slot = djk_atomicAdd_global_list(0, 1u);
    if ((slot < hp.dimensions.z)) {
        djk_atomicStore_global_list(1u+slot, id.x);
    }
}

float source_segment_distance(float2 u, float2 a, float2 b) {
    let ua = u-a;
    let ba = b-a;
    let numerator=dot(ua,ba);
    let denominator=dot(ba,ba);
    var h=djk_select(0.0,1.0,numerator>0.0);
    if ((denominator!=0.0)) { h=min(max(numerator/denominator,0.0),1.0); }
    return length(ua-ba*h);
}

[shader("compute")]
[numthreads(8,8,1)]
void hash2(uint3 id : SV_DispatchThreadID) {
    let dims = hp.dimensions.xy;
    if ((any(id.xy >= dims))) { return; }
    
    let u = (float2(id.xy)+float2(0.5))/float2(dims);
    let factor = float(max(dims.x,dims.y))/hp.factors.x;
    let base = (id.y*dims.x+id.x)*(1u+hp.dimensions.w);

    let count = min(djk_atomicLoad_global_list(0), hp.dimensions.z);
    var kept = 0u;
    for (var i=0u; i<count; i+=1u) {
        let idx = djk_atomicLoad_global_list(1u+i);
        let s = strokes[idx];
        let d = source_segment_distance(u,s.brush.position.xy,s.brush.previous.xy);

        let q = round((d-s.radius_unit)*factor)/factor;
        if ((q < 2.0*s.radius_unit)) {
            if ((kept < hp.dimensions.w)) {
                cell_list[base+1u+kept] = idx;
                kept += 1u;
            }
        }
    }
    cell_list[base] = kept;
}
