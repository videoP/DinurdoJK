// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/OceanFFT.js:349-366; entry points: main; stage: compute.
// OceanFFT; compute; entries: main; upstream label: Ocean Conjugate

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

[shader("compute")]
[numthreads(16, 16, 1)]
void main( uint3 gid : SV_DispatchThreadID ) {
	let x = int( gid.x ); let y = int( gid.y ); let c = int( gid.z );
	let base = c * 65536;
	let idx = base + y * 256 + x;
	let xm = ( 256 - x ) % 256;
	let ym = ( 256 - y ) % 256;
	let idxm = base + ym * 256 + xm;
	let hm = h0[ idxm ].xy;
	let cur = h0[ idx ].xy;
	tmp[ idx ] = float4( cur.x, cur.y, hm.x, - hm.y );
}
