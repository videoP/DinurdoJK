// WP04 source candidate, offline assembled before translation.
// Extracted Rust raw string SHADER
#include "../translated/wp04_compat.slang"

[[vk::binding(0, 0)]] Texture2D<float4> src : register(t0, space0);
[[vk::binding(1, 0)]] RWStructuredBuffer<float4> dst : register(u1, space0);
[shader("compute")]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    let size = wp_dims(src);
    if (id.x >= size.x || id.y >= size.y) { return; }
    dst[id.y * size.x + id.x] = wp_load(src, int2(id.xy), 0);
}

