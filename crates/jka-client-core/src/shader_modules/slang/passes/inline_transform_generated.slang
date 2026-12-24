// inline_transform. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

struct Pose {
    float4 axis0;
    float4 axis1;
    float4 axis2;
    float4 origin;
    uint4 params;
};

[[vk::binding(0, 0)]] StructuredBuffer<float> base : register(t0, space0);

uint djk_length_base() { uint n, stride; base.GetDimensions(n,stride); return n; }

[[vk::binding(1, 0)]] RWStructuredBuffer<float> vertices : register(u1, space0);

uint djk_length_vertices() { uint n, stride; vertices.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] ConstantBuffer<Pose> pose : register(b2, space0);

float3 rotate_render(float3 v);


float3 rotate_render(float3 v) {
let local = float3(v.x, -v.z, v.y);
    let world = pose.axis0.xyz * local.x + pose.axis1.xyz * local.y + pose.axis2.xyz * local.z;
    return float3(world.x, world.z, -world.y);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void transform(uint3 id : SV_DispatchThreadID) {
let i = id.x;
    if (i >= pose.params.x) { return; }
    let src = i * 6u;
    let dst = pose.params.y + i * pose.params.z;
    let p = rotate_render(float3(base[src], base[src + 1u], base[src + 2u]))
        + float3(pose.origin.x, pose.origin.z, -pose.origin.y);
    let packed = float3(base[src + 3u], base[src + 4u], base[src + 5u]);
    var n = packed;
    if ((packed.z > 2048.0)) {
        var axis = float3(packed.xy, 1.0-abs(packed.x)-abs(packed.y));
        if ((axis.z < 0.0)) {
            axis = float3((1.0-abs(axis.yx))*djk_select(float2(-1.0),float2(1.0),axis.xy>=float2(0.0)),axis.z);
        }
        let rotated = rotate_render(axis);
        let oct = rotated / max(dot(abs(rotated),float3(1.0)),1e-20);
        n = float3(oct.xy,packed.z);
        if ((oct.z < 0.0)) {
            n = float3((1.0-abs(oct.yx))*djk_select(float2(-1.0),float2(1.0),oct.xy>=float2(0.0)),packed.z);
        }
    } else if ((packed.z != -1337.0)) {
        n = rotate_render(packed);
        let length_sq = dot(n, n);
        if (length_sq > 1.0e-20) { n *= 1.0 / sqrt(length_sq); }
    }
    vertices[dst] = p.x;
    vertices[dst + 1u] = p.y;
    vertices[dst + 2u] = p.z;
    let normal = dst + pose.params.w;
    vertices[normal] = n.x;
    vertices[normal + 1u] = n.y;
    vertices[normal + 2u] = n.z;
}
