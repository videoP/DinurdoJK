// photo_downsample. Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"

#ifndef DJK_FACTOR
#define DJK_FACTOR 2
#endif
static const int FACTOR = DJK_FACTOR;

[[vk::binding(0, 0)]] Texture2D<float4> source : register(t0, space0);


[shader("vertex")]
float4 vs_main(uint index : SV_VulkanVertexID) : SV_Position {
let uv = float2(float((index << 1u) & 2u), float(index & 2u));
    return float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
}


[shader("fragment")]
float4 fs_main(float4 pos : SV_Position) : SV_Target0 {
let base = int2(pos.xy) * FACTOR;
    var sum = float4(0.0);
    for (var y = 0; y < FACTOR; y++) {
        for (var x = 0; x < FACTOR; x++) {
            sum += textureLoad(source, base + int2(x,y), 0);
        }
    }
    return sum / float(FACTOR * FACTOR);
}
