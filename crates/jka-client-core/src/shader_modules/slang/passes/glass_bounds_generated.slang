// glass_bounds. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Params {
    uint2 full;
    uint2 djk_half;
    uint edge_pad;
    uint blur_pad;
    uint use_depth;
    uint _pad;
};

[[vk::binding(0, 0)]] Texture2D<float4> mask : register(t0, space0);

[[vk::binding(1, 0)]] Texture2D<float4> scene_depth : register(t1, space0);

[[vk::binding(2, 0)]] RWStructuredBuffer<uint> accum : register(u2, space0);

uint djk_length_accum() { uint n, stride; accum.GetDimensions(n,stride); return n; }

[[vk::binding(3, 0)]] RWStructuredBuffer<uint4> result : register(u3, space0);

uint djk_length_result() { uint n, stride; result.GetDimensions(n,stride); return n; }

[[vk::binding(4, 0)]] ConstantBuffer<Params> params : register(b4, space0);

groupshared uint local[5];

uint2 padded(uint lo, uint hi, uint pad, uint limit);


[shader("compute")]
[numthreads(16, 16, 1)]
void reduce(uint3 gid : SV_DispatchThreadID, uint index : SV_GroupIndex) {
if ((index < 5u)) { local[index] = 0u; }
    GroupMemoryBarrierWithGroupSync();
    if ((all(gid.xy < params.full))) {
        let value = textureLoad(mask, int2(gid.xy), 0);
        var covered = value.w > 0.0;
        if ((covered && params.use_depth != 0u)) {
            
            
            let glass = value.z / max(value.w, 0.001);
            let scene = textureLoad(scene_depth, int2(gid.xy), 0).r;
            covered = scene >= glass * 0.98 - 4.0;
        }
        if ((covered)) {
            InterlockedMax(local[0], 1u);
            InterlockedMax(local[1], gid.x);
            InterlockedMax(local[2], gid.y);
            InterlockedMax(local[3], params.full.x - 1u - gid.x);
            InterlockedMax(local[4], params.full.y - 1u - gid.y);
        }
    }
    GroupMemoryBarrierWithGroupSync();
    if ((index == 0u && local[0] != 0u)) {
        InterlockedMax(accum[0], 1u);
        InterlockedMax(accum[1], local[1]);
        InterlockedMax(accum[2], local[2]);
        InterlockedMax(accum[3], local[3]);
        InterlockedMax(accum[4], local[4]);
    }
}


uint2 padded(uint lo, uint hi, uint pad, uint limit) {
return uint2(djk_select(0u, lo - pad, lo > pad), min(hi + 1u + pad, limit));
}


[shader("compute")]
[numthreads(1, 1, 1)]
void finalize() {
result[3] = uint4(params.full, 0u, 0u);
    if ((accum[0] == 0u)) {
        result[0] = uint4(0u, 0u, 1u, 0u);
        result[1] = uint4(0u);
        result[2] = uint4(0u);
        return;
    }
    let lo = uint2(params.full.x - 1u - accum[3], params.full.y - 1u - accum[4]);
    let hi = uint2(accum[1], accum[2]);
    let edge_x = padded(lo.x, hi.x, params.edge_pad, params.full.x);
    let edge_y = padded(lo.y, hi.y, params.edge_pad, params.full.y);
    
    let region = uint4(edge_x.x / 2u, edge_y.x / 2u,
        min((edge_x.y + 1u) / 2u, params.djk_half.x), min((edge_y.y + 1u) / 2u, params.djk_half.y));
    result[0] = uint4((region.z - region.x + 7u) / 8u, (region.w - region.y + 7u) / 8u, 1u, 0u);
    result[1] = region;
    let blur_x = padded(lo.x, hi.x, params.blur_pad, params.full.x);
    let blur_y = padded(lo.y, hi.y, params.blur_pad, params.full.y);
    result[2] = uint4(blur_x.x, blur_y.x, blur_x.y, blur_y.y);
}
