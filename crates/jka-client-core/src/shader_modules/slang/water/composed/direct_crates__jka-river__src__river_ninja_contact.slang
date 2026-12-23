// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"




struct Controls {
    float4 extent;
    uint4 count;
};struct Track {
    float4 origin;
    float4 previous;
    float4 mins;
    float4 maxs;
    float4 velocity;
    float4 previous_velocity;
    uint4 ids;
};[[vk::binding(0, 0)]] ConstantBuffer<Controls> controls : register(b0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> state : register(t1, space0);
[[vk::binding(2, 0)]] StructuredBuffer<Track> tracks : register(t2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<Atomic<uint>> contact : register(u3, space0);

[shader("compute")]
[numthreads(64, 1, 1)]
void contacts(uint3 group : SV_GroupID, uint lane : SV_GroupIndex) {
    let actor = group.x;
    if (actor >= controls.count.x) { return; }
    let t = tracks[actor];
    let dims = wp_dims(state, 0);
    let cell = controls.extent.xy / float2(dims);
    var lo_f = ceil((t.mins.xy + 0.5 * controls.extent.xy) / cell - 0.5);
    var hi_f = floor((t.maxs.xy + 0.5 * controls.extent.xy) / cell - 0.5);
    
    
    if (t.mins.w != 0.0) {
        lo_f = floor((t.origin.xy + 0.5 * controls.extent.xy) / cell);
        hi_f = lo_f;
    }
    
    if (any(hi_f < float2(0.0)) || any(lo_f >= float2(dims))) { return; }
    let lo = uint2(max(lo_f, float2(0.0)));
    let hi = uint2(min(hi_f, float2(dims - uint2(1))));
    if (any(lo > hi)) { return; }
    let span = hi - lo + uint2(1);
    for (var index = lane; index < span.x * span.y; index += 64u) {
        let at = int2(lo + uint2(index % span.x, index / span.x));
        let depth = wp_load(state, at, 1, 0).x;
        let height = wp_load(state, at, 0, 0).x;
        if (depth > 1e-5 && height >= t.mins.z && height <= t.maxs.z) {
            (contact[actor]).or(1u);
            return;
        }
    }
}


