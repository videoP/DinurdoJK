// WP03 source port; original WGSL remains authoritative until validation.
#include "abi.slang"
// Stage-1 candidate occlusion probe. NOT YET DISPATCHED by Renderer.
// See OCCLUSION_HANDOFF.md for GPU->CPU latency and draw integration.
// A result of 1 means a conservative raster occlusion proof; 0 means
// potentially visible / indeterminate (including missing depth).
//
// CPU supplies renderer-space bounds. A node/group can be represented by
// one box; MD3 surfaces must use the enclosing prop bounds, not per-stage
// UV/material metadata. Only opaque+masked depth-writing world geometry may
// seed the pyramid. A transparently composited FX emitter does not occlude.
struct Camera {
    float4 view_proj[4];
    float4 camera_pos_time;
};
struct ProbeBox {
    float4 minimum;
    float4 maximum;
};
struct Settings {
    uint count;
    uint mip_count;
    uint _padding0;
    uint _padding1;
};
[[vk::binding(0, 0)]] ConstantBuffer<Camera> camera : register(b0, space0);
[[vk::binding(0, 1)]] StructuredBuffer<ProbeBox> boxes : register(t0, space1);
[[vk::binding(1, 1)]] RWStructuredBuffer<uint> is_occluded : register(u1, space1);
[[vk::binding(2, 1)]] Texture2D<float> pyramid : register(t2, space1);
[[vk::binding(3, 1)]] ConstantBuffer<Settings> settings : register(b3, space1);

float3 corner(ProbeBox bounds, uint index) {
    return float3(
        select((index & 1u) != 0u, bounds.maximum.x, bounds.minimum.x),
        select((index & 2u) != 0u, bounds.maximum.y, bounds.minimum.y),
        select((index & 4u) != 0u, bounds.maximum.z, bounds.minimum.z));
}

bool hidden(ProbeBox bounds) {
    var uv_min = float2(1.0);
    var uv_max = float2(0.0);
    var near_depth = 0.0;
    for (uint i = 0u; i < 8u; i += 1u) {
        let projected = project(camera.view_proj, float4(corner(bounds, i), 1.0));
        // A box intersecting the near plane is unbounded in screen space.
        if (projected.w <= 0.0001 || projected.z > projected.w || projected.z < 0.0) {
            return false;
        }
        let ndc = projected.xy / projected.w;
        let uv = float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        uv_min = min(uv_min, uv);
        uv_max = max(uv_max, uv);
        near_depth = max(near_depth, projected.z / projected.w);
    }
    // Off-screen boxes are not occlusion proofs; frustum culling owns those.
    if (uv_max.x < 0.0 || uv_max.y < 0.0 || uv_min.x > 1.0 || uv_min.y > 1.0) {
        return false;
    }
    uv_min = clamp(uv_min, float2(0.0), float2(1.0));
    uv_max = clamp(uv_max, float2(0.0), float2(1.0));
    let dimensions = float2(dimensions(pyramid, 0));
    let footprint = max((uv_max.x - uv_min.x) * dimensions.x,
                        (uv_max.y - uv_min.y) * dimensions.y);
    let mip = min(uint(max(0.0, ceil(log2(max(footprint, 1.0))))),
                  max(settings.mip_count, 1u) - 1u);
    let dims = dimensions(pyramid, mip);
    let last = max(dims, uint2(1u)) - uint2(1u);
    let c0 = min(uint2(uv_min * float2(dims)), last);
    let c1 = min(uint2(float2(uv_min.x, uv_max.y) * float2(dims)), last);
    let c2 = min(uint2(float2(uv_max.x, uv_min.y) * float2(dims)), last);
    let c3 = min(uint2(uv_max * float2(dims)), last);
    let farthest_occluder = min(
        min(pyramid.Load(int3(int2(c0), int(mip))),
            pyramid.Load(int3(int2(c1), int(mip)))),
        min(pyramid.Load(int3(int2(c2), int(mip))),
            pyramid.Load(int3(int2(c3), int(mip)))));
    // Reversed Z: the minimum depth within a footprint is the farthest.
    // A hole in the depth buffer reads zero and conservatively keeps the box.
    return near_depth < farthest_occluder * 0.9998;
}

[shader("compute")] [numthreads(64, 1, 1)]
void cs_main(uint3 gid : SV_DispatchThreadID) {
    let i = gid.x;
    if (i >= settings.count || i >= countOf(boxes) || i >= countOf(is_occluded)) {
        return;
    }
    is_occluded[i] = uint(hidden(boxes[i]));
}

