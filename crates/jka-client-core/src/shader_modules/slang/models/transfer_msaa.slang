#include "djk_shared/scene_transfer_interface.slang"

#ifndef DJK_LEGACY_ENCODED_BLEND
#define DJK_LEGACY_ENCODED_BLEND false
#endif
static const bool LEGACY_ENCODED_BLEND = DJK_LEGACY_ENCODED_BLEND;
#include "djk_shared/fullscreen_vertex.slang"

// One screen tile as a strip, at the nearest depth a blended surface has in it
// (renderer/world/transfer_tiles.rs).
[shader("vertex")]
float4 tile(uint i : SV_VulkanVertexID, [[vk::location(0)]] float4 rect : TEXCOORD0,
    [[vk::location(1)]] float depth : TEXCOORD1) : SV_Position {
    return float4((i & 1u) != 0u ? rect.z : rect.x, (i & 2u) != 0u ? rect.w : rect.y, depth, 1.0);
}

[shader("fragment")]
float4 encode(float4 p : SV_Position, uint sample_ : SV_SampleIndex) : SV_Target0 {
    let c = image.Load(int2(p.xy), int(sample_));
    return float4(legacy_effect_encode(c.rgb),c.a);
}

[shader("fragment")]
float4 decode(float4 p : SV_Position, uint sample_ : SV_SampleIndex) : SV_Target0 {
    let c = image.Load(int2(p.xy), int(sample_));
    return float4(legacy_effect_decode(c.rgb),c.a);
}
#include "djk_shared/model_color_transfer.slang"
