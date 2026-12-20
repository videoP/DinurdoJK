// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#ifndef TW_MODULE_TW_WATERLINE
#define TW_MODULE_TW_WATERLINE
#include "tw_wgsl_compat.slang"
#include "tw_client_interface.slang"
// Source: WP1 Underwater__composite; scoped lens classification and meniscus.
#include "tw_frame.slang"

#include "tw_ocean_params.slang"
struct WaterSurfaceParams {
	float amplitude;
	float slopeScale;
	float foamCoverage;
	float foamSharpness;
	float foamScale;
};
struct UnderwaterParams {
	float4x4 camWorld;
	float3 camPos;
	float lensDistance;
	float4 proj;
	float shafts;
	float band;
	float enabled;
	float torchBeam;
	float hasShafts;
	// r_tidewaterFrozen: share of the light reaching the water under the slush (1 open sea)
	float iceLight;
};
[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame;
[[vk::binding(1, 0)]] SamplerState smpLinearRepeat;
[[vk::binding(2, 0)]] SamplerState smpLinearClamp;
[[vk::binding(4, 0)]] SamplerState smpAnisoRepeat;
[[vk::binding(0, 1)]] StructuredBuffer<float4> waterQueryResults;
[[vk::binding(1, 1)]] Texture2DArray<float4> oceanDisplacement;
[[vk::binding(2, 1)]] Texture2DArray<float4> oceanDerivatives;
[[vk::binding(3, 1)]] ConstantBuffer<OceanParams> ocean;
[[vk::binding(4, 1)]] ConstantBuffer<WaterSurfaceParams> waterSurface;
[[vk::binding(12, 1)]] Texture2D<float4> underwaterMask;
[[vk::binding(13, 1)]] ConstantBuffer<UnderwaterParams> underwaterParams;
[[vk::binding(14, 1)]] Texture2D<float4> underwaterMediumTex;
#include "tw_common_a74bdbf8.slang"

#include "tw_depth_ca6467fa.slang"

#include "tw_hashes_5e5c27b3.slang"

#include "tw_noise_89625dda.slang"

#include "tw_normals_2a135b94.slang"

#include "tw_color_bd4a2737.slang"

#include "tw_water_query_d976fccc.slang"

#include "tw_ocean_79c94119.slang"

#include "tw_surface_attenuation_7ea8f757.slang"

#include "tw_water_query_height_faf26cdd.slang"

// ---- waterQueryAll

// ---- underwater

static const float UW_STRADDLE = 0.35;
static const int UW_BAND = 16;
static const float UW_IOR = 1.333;

// reversed-Z depth -> view Z (negative)
float underwaterViewZ( float d ) {
	let n = underwaterParams.proj.z; let f = underwaterParams.proj.w;
	return n * f / ( ( n - f ) * d - n );
}

// view-space ray for screen uv (unnormalized, z = -1)
float3 underwaterViewRay( float2 uv ) {
	let ndc = float2( uv.x * 2.0 - 1.0, ( 1.0 - uv.y ) * 2.0 - 1.0 );
	return float3( ndc.x / underwaterParams.proj.x, ndc.y / underwaterParams.proj.y, -1.0 );
}

float3 underwaterWorldDir( float2 uv ) {
	return normalize( ( mul( float4( underwaterViewRay( uv ), 0.0 ), underwaterParams.camWorld ) ).xyz );
}

float _uwDepthAt( float2 uv ) { return postDepthLoad( uv, 1 ); }

// Medium at the near clip plane for each pixel (1: water, 0: air).
//  - a water surface in view: the side it is seen from (written by the water material) is the
//    medium between the lens and the surface
//  - no surface in view: the ray never crosses the surface beyond the lens, so it is in the medium
//    of its far end: an object hit below the surface is in water; the sky is air (a downward ray
//    that reaches nothing is in water)
// The waterline on the lens is then exactly where the rendered surface crosses the near plane:
// the surface fragments on one side end right there, and the far ends on the other side agree.
// Farther than STRADDLE from the surface the near plane can't reach it: the camera's medium.
// WP1 IN SCOPE: lens medium classification; preserve exactly.
float underwaterMedium( float2 uv ) {
	let size = (float2)(twDimensions( underwaterMask ));
	let px = (int2)(clamp( uv, (float2)(0.0), (float2)(0.9999) ) * size);
	let m = underwaterMask.Load( int3(int2(px), int(0)) );
	let camH = underwaterParams.camPos.y - waterQueryCameraState().x;
	var water = twSelect( 0.0, 1.0, camH < 0.0 );
	if ( m.y > 0.5 ) {
		water = m.x;
	} else if ( abs( camH ) < UW_STRADDLE ) {
		let d = _uwDepthAt( uv );
		let ray = underwaterViewRay( uv );
		let dirW = ( mul( float4( ray, 0.0 ), underwaterParams.camWorld ) ).xyz;
		if ( d < 1e-7 ) {
			water = twSelect( 0.0, 1.0, dirW.y < 0.0 );
		} else {
			let q = underwaterParams.camPos + dirW * ( - underwaterViewZ( d ) );
			water = twSelect( 0.0, 1.0, q.y < waterQueryHeightAtXZ( q.xz ) );
		}
	}
	return water;
}


// WP1 IN SCOPE: medium target lookup.
float _uwMed( int2 pc, int dy, int2 mSize ) {
	return underwaterMediumTex.Load( int3(int2(int2( pc.x, clamp( pc.y + dy, 0, mSize.y - 1 ) )), int(0)) ).r;
}

// pixel: fragment coordinate of the composite (screenCoordinate)
// WP1 IN SCOPE: lens medium lookup and vertical search.
float4 underwaterComposite( float2 uv, float2 pixel, float3 skyIrradiance ) {
	let mSize = (int2)(twDimensions( underwaterMediumTex ));
	let pc = clamp( (int2)(uv * (float2)(mSize)), (int2)(0), mSize - 1 );
	let here = _uwMed( pc, 0, mSize );
	let under = here > 0.5;

	// distance to the waterline on the lens in pixels, searched vertically (the line runs roughly
	// across the screen: no camera roll, and over the few cm of the lens the surface is a plane)
	var lineDist = 1e4;
	var lineDir = 0.0; // uv.y direction toward the other medium
	let camH = underwaterParams.camPos.y - waterQueryCameraState().x;
	if ( abs( camH ) < UW_STRADDLE ) {
		let flips = abs( _uwMed( pc, -8, mSize ) - here ) + abs( _uwMed( pc, 8, mSize ) - here ) + abs( _uwMed( pc, -UW_BAND, mSize ) - here ) + abs( _uwMed( pc, UW_BAND, mSize ) - here );
		if ( flips > 0.5 ) {
			for ( var i = 1; i < UW_BAND + 1; i++ ) {
				let up = abs( _uwMed( pc, -i, mSize ) - here ) > 0.5;
				let down = abs( _uwMed( pc, i, mSize ) - here ) > 0.5;
				if ( lineDist > 1e3 && ( up || down ) ) {
					lineDist = float( i ) - 0.5;
					lineDir = twSelect( 1.0, -1.0, up );
				}
			}
		}
	}

	// WP1 IN SCOPE: meniscus refraction / rounded edge.
	// ---- meniscus band: rounded water edge acting like a cylindrical lens; samples are pushed
	// away from the line on both sides
	let bandW = underwaterParams.band;
	let tBand = clamp( lineDist / bandW, 0.0, 1.0 );
	let bendPx = tBand * sqrt( max( 1.0 - tBand * tBand, 0.0 ) ) * bandW * 0.8;
	let uvB = uv - float2( 0.0, lineDir * bendPx / float( mSize.y ) );
	let base = postSceneSample( uvB );

	var result = base;

	// Client existing underwater path, sampled at the bent UV to retain the meniscus.
	if ( under && underwaterParams.enabled > 0.5 ) { result = twSubmergedSceneColor( uvB ); }

	// WP1 DEFERRED END; IN SCOPE: dark contact line and bright rim.
	// meniscus contact line and bright rim
	let twLine = smoothstep( 2.0, 0.0, lineDist );
	let rim = smoothstep( bandW, bandW * 0.4, lineDist ) * smoothstep( 0.5, 2.5, lineDist );
	let withLine = result * ( 1.0 - twLine * 0.55 ) + rim * 0.15 * ( skyIrradiance * 2.5 + frame.sunColor * 0.02 );
	return float4( withLine, 1.0 );
}



#endif

