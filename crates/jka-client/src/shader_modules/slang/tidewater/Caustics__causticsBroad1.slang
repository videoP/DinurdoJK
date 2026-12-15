// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/Caustics.js:32-119; entry points: vs, fs; stage: render.
// Caustics; render; entries: vs, fs; upstream label: causticsBroad1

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
[[vk::binding(0, 1)]] Texture2DArray<float4> oceanDisplacement;
[[vk::binding(1, 1)]] Texture2DArray<float4> oceanDerivatives;
[[vk::binding(2, 1)]] ConstantBuffer<OceanParams> ocean;
#include "djk_shared/tw_common_a74bdbf8.slang"

#include "djk_shared/tw_depth_ca6467fa.slang"

#include "djk_shared/tw_hashes_5e5c27b3.slang"

#include "djk_shared/tw_noise_89625dda.slang"

#include "djk_shared/tw_normals_2a135b94.slang"

#include "djk_shared/tw_color_bd4a2737.slang"

#include "djk_shared/tw_ocean_79c94119.slang"

struct CauOut { float4 pos : SV_Position; [[vk::location(0)]] float2 vOld : TEXCOORD0; [[vk::location(1)]] float2 vNew : TEXCOORD1;};

[shader("vertex")] CauOut vs( uint vi : SV_VulkanVertexID ) {
	// vertex of a 218 x 218 quad grid over [-margin, 1 + margin]^2 (indexed)
	let cx = vi % 219u; let cy = vi / 219u;
	let uv = (float2)(uint2( cx, cy )) / 218.0 * 1.7000 - 0.3500;
	let d = oceanDerivatives.SampleLevel( smpLinearRepeat, float3(uv, float(2)), 0.500 );
	let s = float2( d.x / max( d.z + 1.0, 0.3 ), d.y / max( d.w + 1.0, 0.3 ) );
	let n = normalize( float3( - s.x, 1.0, - s.y ) );
	let T = refract( - frame.sunDir, n, 1.0 / 1.333 );
	let tDown = max( - T.y, 0.15 );
	// flat-surface refraction offset is removed so the pattern stays registered with the
	// entry point (the lookup re-applies it with the real depth)
	let T0 = refract( - frame.sunDir, float3( 0.0, 1.0, 0.0 ), 1.0 / 1.333 );
	let off = ( T.xz / tDown - T0.xz / max( - T0.y, 0.15 ) ) * 9.000;
	let p = uv * 33.3;
	let qq = p + off;
	CauOut o = {};
	o.vOld = p;
	o.vNew = qq;
	let ndc = qq / 33.3 * 2.0 - 1.0;
	o.pos = float4( ndc.x, ndc.y, 0.0, 1.0 );
	return o;
}

[shader("fragment")] float4 fs( CauOut twIn ) : SV_Target0 {
	// area ratio between the surface patch and its image on the floor
	let ao = abs( ddx( twIn.vOld ).x * ddy( twIn.vOld ).y - ddx( twIn.vOld ).y * ddy( twIn.vOld ).x );
	let an = abs( ddx( twIn.vNew ).x * ddy( twIn.vNew ).y - ddx( twIn.vNew ).y * ddy( twIn.vNew ).x );
	// soft limit: a single nearly-folded cell must not become a flat white hot spot (the
	// finite sun disk spreads real caustic peaks to a few times the mean anyway)
	let I = ao / max( an + ao * ( 1.0 / 8.0 ), 1e-9 );
	return float4( 0.0, I, 0.0, 1.0 );
}

