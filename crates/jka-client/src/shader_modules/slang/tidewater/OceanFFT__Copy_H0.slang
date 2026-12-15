// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/OceanFFT.js:368-385; entry points: main; stage: compute.
// OceanFFT; compute; entries: main; upstream label: Ocean Copy H0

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
[[vk::binding(0, 1)]] RWStructuredBuffer<float4> h0;
[[vk::binding(1, 1)]] RWStructuredBuffer<float4> tmp;
[[vk::binding(2, 1)]] RWStructuredBuffer<float> foam;

[shader("compute")]
[numthreads(16, 16, 1)]
void main( uint3 gid : SV_DispatchThreadID ) {
	let idx = gid.z * 65536u + gid.y * 256u + gid.x;
	h0[ idx ] = tmp[ idx ];
	foam[ idx ] = 0.0;
}
