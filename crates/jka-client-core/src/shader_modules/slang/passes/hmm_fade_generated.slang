// hmm_fade. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"
float2 unpack2x16snorm(uint v) { return unpackSnorm2x16ToFloat(v); }

struct Record {
    float3 base;
    uint base_normal;
    float3 full;
    uint full_normal;
};

struct Params {
    float3 eye;
    uint segment_count;
    float distance;
    float inverse_blend;
    uint total;
    uint groups_x;
};

[[vk::binding(0, 0)]] StructuredBuffer<Record> records : register(t0, space0);

uint djk_length_records() { uint n, stride; records.GetDimensions(n,stride); return n; }

[[vk::binding(1, 0)]] RWStructuredBuffer<float> vertices : register(u1, space0);

uint djk_length_vertices() { uint n, stride; vertices.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] ConstantBuffer<Params> params : register(b2, space0);

[[vk::binding(3, 0)]] StructuredBuffer<uint2> segments : register(t3, space0);

uint djk_length_segments() { uint n, stride; segments.GetDimensions(n,stride); return n; }

float3 decode_normal(uint packed);


float3 decode_normal(uint packed) {
let e = unpack2x16snorm(packed);
    var n = float3(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += djk_select(t, -t, n.x >= 0.0);
    n.y += djk_select(t, -t, n.y >= 0.0);
    return normalize(n);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void fade(uint3 id : SV_DispatchThreadID) {
let i = id.y * params.groups_x * 64u + id.x;
    if (i >= params.total) { return; }
    var low = 0u;
    var high = params.segment_count - 1u;
    while (low < high) {
        let mid = (low + high + 1u) / 2u;
        if (segments[mid].y <= i) { low = mid; } else { high = mid - 1u; }
    }
    let vertex = segments[low].x + (i - segments[low].y);
    let r = records[vertex];
    
    let dist = distance(r.base, params.eye);
    float amount = (float)0;
    if (params.inverse_blend > 0.0) {
        amount = clamp((params.distance - dist) * params.inverse_blend, 0.0, 1.0);
    } else {
        amount = step(dist, params.distance);
    }
    let pos = lerp(r.base, r.full, amount);
    var packed = r.base_normal;
    if (amount > 0.0) { packed = r.full_normal; }
    let normal = decode_normal(packed);
    let offset = vertex * 15u;
    vertices[offset] = pos.x;
    vertices[offset + 1u] = pos.y;
    vertices[offset + 2u] = pos.z;
    vertices[offset + 7u] = normal.x;
    vertices[offset + 8u] = normal.y;
    vertices[offset + 9u] = normal.z;
}
