// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"
#include "djk_shared/interface__Parameters_e14aba14c702.slang"
[[vk::binding(2, 0)]] Texture2D<float4> encoded_input : register(t2, space0);
[[vk::binding(3, 0)]] [vk::image_format(WP_FIELD_IMAGE_FORMAT)] RWTexture2D<float4> encoded_output : register(u3, space0);
[[vk::binding(4, 0)]] SamplerState zone_sampler : register(s4, space0);
#include "djk_shared/materials__normalized_32d5070f5cd8.slang"


