// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/Caustics.js:32-119; none; stage: render.
// DinurdoJK: adds the half-size target of the wide triangles to causticsFine1's channel.

#include "djk_shared/tw_frame.slang"


#include "djk_shared/tw_ocean_params.slang"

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
[[vk::binding(0, 1)]] Texture2D<float4> wide;

struct WideOut { float4 pos : SV_Position; [[vk::location(0)]] float2 uv : TEXCOORD0; };

[shader("vertex")] WideOut vs( uint vi : SV_VulkanVertexID ) {
	let p = float2( vi == 1u ? 3.0 : -1.0, vi == 2u ? 3.0 : -1.0 );
	WideOut o = {};
	o.pos = float4( p, 0.0, 1.0 );
	o.uv = float2( p.x * 0.5 + 0.5, 0.5 - p.y * 0.5 );
	return o;
}

[shader("fragment")] float4 fs( WideOut twIn ) : SV_Target0 {
	return float4( 0.0, wide.SampleLevel( smpLinearRepeat, twIn.uv, 0.0 ).x, 0.0, 0.0 );
}
