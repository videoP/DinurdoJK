// WP04 translated source fragment: crates/blue-water-gpu/src/crest_composite.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.

[[vk::binding(0, 0)]] RWStructuredBuffer<float> partial : register(u0, space0);
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> limits : register(u1, space0);
[[vk::binding(2, 0)]] ConstantBuffer<float4> elapsed : register(b2, space0);
groupshared float peak[64];

[shader("compute")]
[numthreads(8, 8, 1)]
void scan(uint3 id : SV_DispatchThreadID, uint lane : SV_GroupIndex, uint3 group : SV_GroupID) {
    
    
    let width = select(id.z == 1u, waves.tile.y * 2.0, waves.tile.x);
    let wp_point = (float2(id.xy) + float2(0.19, 0.61)) * (width / 128.0) - float2(width * 0.5);
    let h = max(min(waves.tile.z / waves.info.z, 0.5), 0.05);
    let dx = (displacement(wp_point + float2(h, 0.0), h) - displacement(wp_point - float2(h, 0.0), h)) / (2.0 * h);
    let dz = (displacement(wp_point + float2(0.0, h), h) - displacement(wp_point - float2(0.0, h), h)) / (2.0 * h);
    
    
    let least = 0.5 * (dx.x + dz.z - length(float2(dx.x - dz.z, dx.z + dz.x)));
    peak[lane] = max(-least, 0.0);
    GroupMemoryBarrierWithGroupSync();
    for (var stride = 32u; stride > 0u; stride /= 2u) {
        if (lane < stride) { peak[lane] = max(peak[lane], peak[lane + stride]); }
        GroupMemoryBarrierWithGroupSync();
    }
    if (lane == 0u) { partial[(group.z * 16u + group.y) * 16u + group.x] = peak[0]; }
}

[shader("compute")]
[numthreads(64, 1, 1)]
void finish(uint lane : SV_GroupIndex) {
    var value = 0.0;
    for (var i = lane; i < 512u; i += 64u) { value = max(value, partial[i]); }
    peak[lane] = value;
    GroupMemoryBarrierWithGroupSync();
    for (var stride = 32u; stride > 0u; stride /= 2u) {
        if (lane < stride) { peak[lane] = max(peak[lane], peak[lane + stride]); }
        GroupMemoryBarrierWithGroupSync();
    }
    if (lane == 0u) {
        limits[0].w = max(peak[0] * 1.05, limits[0].w * exp(-max(elapsed.z, 0.0) * 0.6));
    }
}


