// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"






uint pool_index(uint slot, uint tile, uint2 lane) {
    return slot * tile * tile + lane.y * tile + lane.x;
}
#include "djk_shared/interface__Commit_65776ad4bc01.slang"
[[vk::binding(1, 0)]] Texture2DArray<float4> depths : register(t1, space0);
#include "djk_shared/screen__capture_depth_01c12e0cfc69.slang"


