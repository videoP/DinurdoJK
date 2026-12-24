// DJK_ROW_MAJOR
// DinurdoJK: the water's sky light (tw_client_djk_water twSkyIrradiance, twHorizonColor), once per
// frame for the whole surface instead of five atlas reads in every pixel.
#include "djk_shared/tw_wgsl_compat.slang"
#include "djk_shared/tw_frame.slang"

[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame;
[[vk::binding(1, 0)]] SamplerState smpLinearRepeat;
[[vk::binding(2, 0)]] SamplerState smpLinearClamp;
[[vk::binding(3, 0)]] SamplerState smpLinearMirror;
[[vk::binding(4, 0)]] SamplerState smpAnisoRepeat;
[[vk::binding(5, 0)]] SamplerState smpAnisoClamp;
[[vk::binding(6, 0)]] SamplerState smpAniso4Repeat;
[[vk::binding(7, 0)]] SamplerState smpNearestClamp;
[[vk::binding(8, 0)]] SamplerState smpNearestRepeat;
[[vk::binding(9, 0)]] SamplerComparisonState smpShadow;
#define TW_NO_POOL_CLIP 1
#include "djk_shared/tw_client_djk_water.slang"
[[vk::binding(2, 1)]] RWStructuredBuffer<float4> skyLight;

[shader("compute")]
[numthreads(1, 1, 1)]
void main() {
	skyLight[TW_SKY_LIGHT_SLOT] = float4(twSkyIrradiance(), 0.0);
	skyLight[TW_SKY_LIGHT_SLOT + 1u] = float4(twHorizonColor(), 0.0);
}
