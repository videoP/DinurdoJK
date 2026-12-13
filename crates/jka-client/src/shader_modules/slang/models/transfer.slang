// WP02 standalone source candidate; derived from live WGSL and composed helpers.
// See RESULTS.md for origin, ABI and unverified backend status.
[[vk::binding(0, 0)]] Texture2D<float4> image : register(t0, space0);

#ifndef DJK_LEGACY_ENCODED_BLEND
#define DJK_LEGACY_ENCODED_BLEND false
#endif
static const bool LEGACY_ENCODED_BLEND = DJK_LEGACY_ENCODED_BLEND;
#include "djk_shared/fullscreen_vertex.slang"

[shader("fragment")]
float4 encode(float4 p : SV_Position) : SV_Target0 {
    let c = image.Load(int3(int2(p.xy), 0));
    return float4(legacy_effect_encode(c.rgb),c.a);
}

[shader("fragment")]
float4 decode(float4 p : SV_Position) : SV_Target0 {
    let c = image.Load(int3(int2(p.xy), 0));
    return float4(legacy_effect_decode(c.rgb),c.a);
}
#include "djk_shared/model_color_transfer.slang"
