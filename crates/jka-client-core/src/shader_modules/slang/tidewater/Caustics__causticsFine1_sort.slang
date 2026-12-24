// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/Caustics.js:32-119; the vertex math of vs; stage: compute.
// DinurdoJK: sorts the triangles of causticsFine1 (its vs, once per cell) for the draws.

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

[[vk::binding(3, 1)]] RWStructuredBuffer<uint> triangles;
// two DrawIndexedIndirect records: the sharp triangles, from the front of the list, and the wide
// ones, from its back
[[vk::binding(4, 1)]] RWStructuredBuffer<uint> draws;

// Triangles stretched past this many times their patch of surface go to the half-size target:
// each adds less than 1/32 of the mean light, evenly over a wide area.
static const float WIDE = 32.0;

// clip position (0..1 over the tile) of a grid vertex; must match vs of causticsFine1
float2 image( uint2 c ) {
	let uv = (float2)( c ) / 436.0 * 1.7000 - 0.3500;
	let d = oceanDerivatives.SampleLevel( smpLinearRepeat, float3(uv, float(3)), 1.000 );
	let s = float2( d.x / max( d.z + 1.0, 0.3 ), d.y / max( d.w + 1.0, 0.3 ) );
	let n = normalize( float3( - s.x, 1.0, - s.y ) );
	let T = refract( - frame.sunDir, n, 1.0 / 1.333 );
	let tDown = max( - T.y, 0.15 );
	let T0 = refract( - frame.sunDir, float3( 0.0, 1.0, 0.0 ), 1.0 / 1.333 );
	let off = ( T.xz / tDown - T0.xz / max( - T0.y, 0.15 ) ) * 4.000;
	return uv + off / 7.1;
}

void emit( float2 a, float2 b, float2 c, uint3 index ) {
	// off the target: nothing to draw
	let lo = min( a, min( b, c ) ); let hi = max( a, max( b, c ) );
	if ( any( hi < (float2)(0.0) ) || any( lo > (float2)(1.0) ) ) { return; }
	let u = b - a; let v = c - a;
	let cell = 1.7000 / 436.0;
	uint at = 0u; uint old = 0u;
	if ( abs( u.x * v.y - u.y * v.x ) > WIDE * cell * cell ) {
		InterlockedAdd( draws[ 7 ], 0xfffffffdu, at );
		InterlockedAdd( draws[ 5 ], 3u, old );
		at -= 3u;
	} else {
		InterlockedAdd( draws[ 0 ], 3u, at );
	}
	triangles[ at ] = index.x; triangles[ at + 1u ] = index.y; triangles[ at + 2u ] = index.z;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void main( uint3 id : SV_DispatchThreadID ) {
	if ( any( id.xy >= (uint2)(436u) ) ) { return; }
	let a = image( id.xy ); let b = image( id.xy + uint2( 1u, 0u ) );
	let c = image( id.xy + uint2( 0u, 1u ) ); let d = image( id.xy + uint2( 1u, 1u ) );
	let i = id.y * 437u + id.x;
	// Caustics.js:50-62, the grid's triangle order
	emit( a, b, c, uint3( i, i + 1u, i + 437u ) );
	emit( c, b, d, uint3( i + 437u, i + 1u, i + 438u ) );
}
