// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "tw_wgsl_compat.slang"
// Source: src/post/PostFX.js:227-231; entry points: vs, fs; stage: render.
// Underwater helpers: src/post/Underwater.js:135-225; composite: 315-431.
// WP13: shared medium classification and shaft dependencies; no PBR local light hook.
// Underwater; render; entries: vs, fs; upstream label: medium

#include "tw_frame.slang"


#include "tw_ocean_params.slang"

struct WaterSurfaceParams {
	float amplitude;
	float slopeScale;
	float foamCoverage;
	float foamSharpness;
	float foamScale;
};

struct SeaDetailParams {
	float2 offset;
	float gustAmount;
	float slickAmount;
	float streakAmount;
};

struct CausticsParams {
	float strength;
};

struct LocalLightParams {
	float4 pos[8];
	float4 col[8];
	float4 dir[8];
	int count;
	float flashOn;
	float2 flashCone;
	float3 flashPos;
	float3 flashDir;
	float3 flashCol;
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
	// r_tidewaterUnderwaterTonemap: 0 off, or when the final post tonemaps the frame itself
	float tonemap;
	// weight of this frame's march in Underwater__shaftsResolve (1 = no usable history)
	float history;
	// r_tidewaterDiveLamp with dynamic lights off, the lamps in use first (tw_dive_lamp.slang); all zero otherwise
	float4 lampPos[4];
	float4 lampDir[4];
	float4 lampColor[4];
	// r_tidewaterMurk: drifting haze and distance softness
	float murk;
	// counts the frames of this effect; frame.frameIndex stands still without TAA or DLSS
	float noiseFrame;
	// 1 for an 8-bit scene target
	float dither;
	float pad0;
	float4 fishAt;
	float4 fishSlope;
	float4 coralAt;
	float4 coralSlope;
	// Underwater__shimmer: strength (1 = HL2), metres from the eye where it is full
	float4 shimmer;
};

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
[[vk::binding(0, 1)]] StructuredBuffer<float4> waterQueryResults;
[[vk::binding(1, 1)]] Texture2DArray<float4> oceanDisplacement;
[[vk::binding(2, 1)]] Texture2DArray<float4> oceanDerivatives;
[[vk::binding(3, 1)]] ConstantBuffer<OceanParams> ocean;
[[vk::binding(4, 1)]] ConstantBuffer<WaterSurfaceParams> waterSurface;
// WP7: keep deferred-dependency guard; shafts use these inputs, classification does not.
#if TW_MEDIUM_DEFERRED_DEPS
[[vk::binding(5, 1)]] Texture2D<float4> seaDetailNoise;
[[vk::binding(6, 1)]] ConstantBuffer<SeaDetailParams> seaDetailParams;
[[vk::binding(7, 1)]] Texture2D<float4> causticsFineTex;
[[vk::binding(8, 1)]] Texture2D<float4> causticsBroadTex;
[[vk::binding(9, 1)]] ConstantBuffer<CausticsParams> caustics;
[[vk::binding(10, 1)]] ConstantBuffer<LocalLightParams> localLights;
#endif
// DinurdoJK: the host depth target is multisampled under MSAA (TW_DEPTH_SAMPLES).
#if TW_DEPTH_SAMPLES > 1
[[vk::binding(11, 1)]] Texture2DMS<float> underwaterDepth;
#else
[[vk::binding(11, 1)]] Texture2D<float> underwaterDepth;
#endif
[[vk::binding(12, 1)]] Texture2D<float4> underwaterMask;
[[vk::binding(13, 1)]] ConstantBuffer<UnderwaterParams> underwaterParams;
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

#if TW_MEDIUM_DEFERRED_DEPS
#include "tw_seaDetail_9ab15d07.slang"

#include "tw_caustics_73c78328.slang"

#include "tw_surface_0b4dc046.slang"

// ---- localLights

// spot profile shared by the shading, the beam and the snow: hot centre, soft edge, faint spill
float localLightsSpotProfile( float cd, float cosInner, float cosOuter ) {
	let m = smoothstep( cosOuter, cosInner, cd );
	return max( m * m, smoothstep( cosOuter - 0.55, cosOuter, cd ) * 0.05 );
}

// WP7: unrelated PBR hook omitted; only spot profile is used by the shaft march.

// WP1 DEFERRED: flashlight/shaft helper module.
// ---- underwater-flash

float uwFlashOn(  ) { return localLights.flashOn; }
float3 uwFlashPos(  ) { return localLights.flashPos; }
float3 uwFlashDir(  ) { return localLights.flashDir; }
float3 uwFlashCol(  ) { return localLights.flashCol; }
float2 uwFlashCone(  ) { return localLights.flashCone; }
#endif

// ---- underwater

static const float UW_STRADDLE = 0.35;
static const int UW_BAND = 16;
static const float UW_IOR = 1.333;
static const float UW_MARCH_M = 36.0; // how far Underwater__shafts marches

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

float _uwDepthAt( float2 uv ) {
#if TW_DEPTH_SAMPLES > 1
	// nearest reversed depth of the pixel's samples, as the host scene copy resolves it
	uint w, h, n;
	underwaterDepth.GetDimensions( w, h, n );
	let p = (int2)(clamp( uv, (float2)(0.0), (float2)(0.9999) ) * float2( float( w ), float( h ) ));
	var d = 0.0;
	for ( var i = 0; i < TW_DEPTH_SAMPLES; i++ ) { d = max( d, underwaterDepth.Load( p, i ) ); }
	return d;
#else
	let size = (float2)(twDimensions( underwaterDepth ));
	return underwaterDepth.Load( int3(int2((int2)(clamp( uv, (float2)(0.0), (float2)(0.9999) ) * size)), int(0)) );
#endif
}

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



// The water is one long gradient, which an 8-bit target cuts into bands.
float3 underwaterDither(float3 color, float2 pixel) {
	let n = frac( 52.9829189 * frac( dot( pixel + underwaterParams.noiseFrame * 5.588238, float2(0.06711056, 0.00583715) ) ) ) - 0.5;
	return max( color + n * ( 2.2 / 255.0 ) * pow( max( color, (float3)(1e-5) ), (float3)(0.545) ), (float3)(0.0) );
}

struct FSIn { float4 pos : SV_Position; [[vk::location(0)]] float2 uv : TEXCOORD0; };
[shader("vertex")] FSIn vs(uint i : SV_VulkanVertexID) {
    let p = float2(float((i << 1u) & 2u), float(i & 2u));
    FSIn o = {}; o.pos = float4(p * 2.0 - 1.0, 0.0, 1.0); o.uv = float2(p.x, 1.0 - p.y); return o;
}
#ifndef TW_MEDIUM_LIBRARY_ONLY
[shader("fragment")] float4 fs(FSIn v) : SV_Target0 { return float4(underwaterMedium(v.uv),0.0,0.0,1.0); }
#endif
