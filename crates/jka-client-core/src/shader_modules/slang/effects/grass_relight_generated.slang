// Ported from WGSL; edit this file.
// Loaded by renderer/screen_slang.rs.
// DJK_ROW_MAJOR
#include "full_compat.slang"
uint pack4x8unorm(float4 v) { uint4 q = uint4(floor(saturate(v) * 255.0 + 0.5)); return q.x | (q.y << 8u) | (q.z << 16u) | (q.w << 24u); }

[[vk::binding(0, 0)]] RWStructuredBuffer<uint> blades : register(u0, space0);

uint djk_length_blades() { uint n, stride; blades.GetDimensions(n,stride); return n; }

[[vk::binding(1, 0)]] StructuredBuffer<uint4> refs : register(t1, space0);

uint djk_length_refs() { uint n, stride; refs.GetDimensions(n,stride); return n; }

[[vk::binding(2, 0)]] Texture2D<float4> page : register(t2, space0);

[[vk::binding(3, 0)]] ConstantBuffer<uint4> settings : register(b3, space0);

float3 sample_page(float2 uv);


float3 sample_page(float2 uv) {
let size = int2(textureDimensions(page));
    let p = clamp(uv, float2(0.0), float2(1.0)) * float2(size) - 0.5;
    let a = int2(floor(p));
    let f = frac(p);
    let hi = size - int2(1);
    let c00 = textureLoad(page, clamp(a, int2(0), hi), 0).rgb;
    let c10 = textureLoad(page, clamp(a + int2(1, 0), int2(0), hi), 0).rgb;
    let c01 = textureLoad(page, clamp(a + int2(0, 1), int2(0), hi), 0).rgb;
    let c11 = textureLoad(page, clamp(a + int2(1, 1), int2(0), hi), 0).rgb;
    return lerp(lerp(c00, c10, f.x), lerp(c01, c11, f.x), f.y);
}


[shader("compute")]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
let i = id.x + id.y * 65536u;
    if (i >= djk_length_refs()) {
        return;
    }
    let r = refs[i];
    let dst = r.x * 6u + 4u;
    if (settings.x != 0u) {
        blades[dst] = r.y;
        return;
    }
    let rgb = sample_page(asfloat(r.zw));
    blades[dst] = (r.y & 0xff000000u) | pack4x8unorm(float4(rgb, 0.0));
}
