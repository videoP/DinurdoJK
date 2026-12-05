// WP04 translated source fragment: crates/blue-water-gpu/src/crest_limits.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.



[[vk::binding(0, 0)]] Texture2DArray<float4> derivatives : register(t0, space0);
[[vk::binding(1, 0)]] Texture2DArray<float4> extras : register(t1, space0);
[[vk::binding(2, 0)]] RWStructuredBuffer<float> partial : register(u2, space0);
[[vk::binding(3, 0)]] RWStructuredBuffer<float4> limits : register(u3, space0);
struct Clock {
    float4 time;
};[[vk::binding(4, 0)]] ConstantBuffer<Clock> clock : register(b4, space0);
groupshared float4 maximum[64];

[shader("compute")]
[numthreads(8, 8, 1)]
void scan(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex, uint3 group : SV_GroupID) {
    let size = wp_dims(derivatives);
    var compression = 0.0;
    if (all(id.xy < size)) {
        let d = wp_load(derivatives, int2(id.xy), int(id.z), 0);
        let cross_term = wp_load(extras, int2(id.xy), int(id.z), 0).x;
        let least = 0.5 * (d.z + d.w - length(float2(d.z - d.w, 2.0 * cross_term)));
        compression = max(-least, 0.0);
    }
    maximum[lane] = float4(compression);
    GroupMemoryBarrierWithGroupSync();
    for (var stride = 32u; stride > 0u; stride /= 2u) {
        if (lane < stride) { maximum[lane] = max(maximum[lane], maximum[lane + stride]); }
        GroupMemoryBarrierWithGroupSync();
    }
    if (lane == 0u) {
        let groups = (size + uint2(7u)) / 8u;
        partial[(group.z * groups.y + group.y) * groups.x + group.x] = maximum[0].x;
    }
}

[shader("compute")]
[numthreads(64, 1, 1)]
void finish(uint lane : SV_GroupIndex) {
    let size = wp_dims(derivatives);
    let groups = (size + uint2(7u)) / 8u;
    let count = groups.x * groups.y;
    let layers = wp_layers(derivatives);
    var value = float4(0.0);
    for (var i = lane; i < count; i += 64u) {
        for (var band = 0u; band < layers; band++) {
            value[band] = max(value[band], partial[band * count + i]);
        }
    }
    maximum[lane] = value;
    GroupMemoryBarrierWithGroupSync();
    for (var stride = 32u; stride > 0u; stride /= 2u) {
        if (lane < stride) { maximum[lane] = max(maximum[lane], maximum[lane + stride]); }
        GroupMemoryBarrierWithGroupSync();
    }
    if (lane == 0u) {
        
        
        limits[0] = float4(max(maximum[0].xyz, limits[0].xyz * exp(-max(clock.time.z, 0.0) * 0.6)), limits[0].w);
    }
}


