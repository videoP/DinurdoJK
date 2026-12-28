// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#ifndef TW_MODULE_TW_UNDERWATER_LIGHTING
#define TW_MODULE_TW_UNDERWATER_LIGHTING
#include "tw_wgsl_compat.slang"
#ifndef TW_UNDERWATER_LIGHTING
#define TW_UNDERWATER_LIGHTING 1
#endif
// DinurdoJK: share of the ambient term's fixed parts, so that r_tidewaterDepthDarkening fades to nothing.
#ifndef TW_DEPTH_SHARE
#define TW_DEPTH_SHARE 1.0
#endif
#if TW_UNDERWATER_LIGHTING == 1 || TW_UNDERWATER_LIGHTING == 2
// Sources: WP1 UnderwaterLighting__lite/full; UnderwaterLighting.js. No PBR wrapper.
#ifndef TW_HOOK_HOST_BINDINGS
#include "tw_frame.slang"

struct UwMapParams {
	float2 origin0;
	float2 origin1;
	float reach;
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
[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame;
[[vk::binding(1, 0)]] SamplerState smpLinearRepeat;
[[vk::binding(2, 0)]] SamplerState smpLinearClamp;
[[vk::binding(4, 0)]] SamplerState smpAnisoRepeat;
[[vk::binding(0, 1)]] Texture2D<float4> uwWaves0;
[[vk::binding(1, 1)]] Texture2D<float4> uwLevel0;
[[vk::binding(2, 1)]] Texture2D<float4> uwWaves1;
[[vk::binding(3, 1)]] Texture2D<float4> uwLevel1;
[[vk::binding(4, 1)]] ConstantBuffer<UwMapParams> uwMapParams;
[[vk::binding(5, 1)]] Texture2D<float4> seaDetailNoise;
[[vk::binding(6, 1)]] ConstantBuffer<SeaDetailParams> seaDetailParams;
[[vk::binding(7, 1)]] Texture2D<float4> causticsFineTex;
[[vk::binding(8, 1)]] Texture2D<float4> causticsBroadTex;
[[vk::binding(9, 1)]] ConstantBuffer<CausticsParams> caustics;
#endif // TW_HOOK_HOST_BINDINGS
#include "tw_common_a74bdbf8.slang"

#ifndef TW_HOOK_HOST_BINDINGS
#include "tw_depth_ca6467fa.slang"
#endif

#include "tw_hashes_5e5c27b3.slang"

#include "tw_noise_89625dda.slang"

#include "tw_normals_2a135b94.slang"

#include "tw_color_bd4a2737.slang"

// ---- uwMap

struct UwMapSample { float height; float2 slope; float foam; float mean; float detailK;};
UwMapSample twMakeUwMapSample( float a0, float2 a1, float a2, float a3, float a4 ) {
    UwMapSample r; r.height = a0; r.slope = a1; r.foam = a2; r.mean = a3; r.detailK = a4; return r;
}


float uwReach(  ) { return uwMapParams.reach; }

// bilinear lookup of the baked maps at xz (near map first, then far; flat sea beyond).
// waves: map A (height, slope, foam) is only read for the full direct term
// (the direct, ambient and shadow position hooks look up the same point: the last lookup is
// remembered; one made with waves serves the calls without)
static float2 uwMemoXZ= (float2)(3.0e38);
static bool uwMemoWaves= false;
static UwMapSample uwMemo = {};
UwMapSample uwMapLookup( float2 xz, bool waves ) {
	if ( all( xz == uwMemoXZ ) && ( uwMemoWaves || ! waves ) ) { return uwMemo; }
	uwMemoXZ = xz;
	uwMemoWaves = waves;
	uwMemo = _uwMapLookup( xz, waves );
	return uwMemo;
}
UwMapSample _uwMapLookup( float2 xz, bool waves ) {
	var a = (float4)(0.0);
	var b = float4( 0.0, 0.9, 0.0, 0.0 );
	let st0 = ( xz - uwMapParams.origin0 ) / 0.25;
	let st1 = ( xz - uwMapParams.origin1 ) / 2;
	if ( all( st0 > (float2)(0.5) ) && all( st0 < (float2)(512.0 - 0.5) ) ) {
		let uv = st0 / 512.0;
		if ( waves ) { a = uwWaves0.SampleLevel( smpLinearClamp, uv, 0.0 ); }
		b = uwLevel0.SampleLevel( smpLinearClamp, uv, 0.0 );
	} else if ( all( st1 > (float2)(0.5) ) && all( st1 < (float2)(512.0 - 0.5) ) ) {
		let uv = st1 / 512.0;
		if ( waves ) { a = uwWaves1.SampleLevel( smpLinearClamp, uv, 0.0 ); }
		b = uwLevel1.SampleLevel( smpLinearClamp, uv, 0.0 );
	}
	return twMakeUwMapSample( frame.seaLevel + a.x, a.yz, a.w, frame.seaLevel + b.x, b.y );
}

#if TW_UNDERWATER_LIGHTING == 2
#include "tw_seaDetail_9ab15d07.slang"

#include "tw_caustics_73c78328.slang"

// ---- hook-derivatives
static float3 lightDPdx= (float3)(0.0);
static float3 lightDPdy= (float3)(0.0);
// Set in uniform fragment control flow before calling modulation hooks.
void twSetUnderwaterDerivatives( float3 P ) { lightDPdx = ddx(P); lightDPdy = ddy(P); }
// ---- hook-directModulation-underwater

float3 hookDirectModulation( float3 P, float3 N ) {
	var result = (float3)(1.0);
	// the pixel's footprint on the ground plane, to filter the caustics over it (screen derivatives
	// taken by shadeSurface in uniform control flow: this hook runs in its branches)
	let gdx = lightDPdx.xz;
	let gdy = lightDPdy.xz;
	// cheap reject: above anything the water reaches
	if ( P.y < frame.seaLevel + uwReach() ) {
		let lw = uwMapLookup( P.xz, true );
		let lwHeight = lw.height;
		let d = max( lwHeight - P.y, 0.0 );
		if ( d > 0.0 ) {
			let under = smoothstep( 0.0, 0.08, d );
			let Ls = refract( - frame.sunDir, float3( 0.0, 1.0, 0.0 ), 1.0 / 1.333 );
			let mu = max( - Ls.y, 0.15 );
			let atten = exp( - ( frame.waterAbsorption + frame.waterScattering ) * d / mu );
			let caust = causticsSampleBaked( P, d, lw.slope, lw.foam, gdx, gdy, lw.detailK );
			result = lerp( (float3)(1.0), atten * caust, under );
		}
	}
	let cloudShadow = 1.0;
	// hills shadowing the island and the bay at low sun (terrain heightfield shadow; the terrain and
	// the rocks apply it in their own lighting model)
	let hill = 1.0;
	return result * cloudShadow * hill;
}

#elif TW_UNDERWATER_LIGHTING == 1
// ---- hook-directModulation-underwater

float3 hookDirectModulation( float3 P, float3 N ) {
	var result = (float3)(1.0);
	// cheap reject: above anything the water reaches
	if ( P.y < frame.seaLevel + uwReach() ) {
		let lwHeight = uwMapLookup( P.xz, false ).mean;
		let d = max( lwHeight - P.y, 0.0 );
		if ( d > 0.0 ) {
			let under = smoothstep( 0.0, 0.08, d );
			let Ls = refract( - frame.sunDir, float3( 0.0, 1.0, 0.0 ), 1.0 / 1.333 );
			let mu = max( - Ls.y, 0.15 );
			let atten = exp( - ( frame.waterAbsorption + frame.waterScattering ) * d / mu );
			let caust = (float3)(1.0);
			result = lerp( (float3)(1.0), atten * caust, under );
		}
	}
	let cloudShadow = 1.0;
	// hills shadowing the island and the bay at low sun (terrain heightfield shadow; the terrain and
	// the rocks apply it in their own lighting model)
	let hill = 1.0;
	return result * cloudShadow * hill;
}

#endif
// ---- hook-ambientModulation-underwater

float3 hookAmbientModulation( float3 P, float3 N ) {
	var result = (float3)(1.0);
	if ( P.y < frame.seaLevel + uwReach() ) {
		// the ambient term only needs the mean water level (no shore evaluation)
		let d = max( uwMapLookup( P.xz, false ).mean - P.y, 0.0 );
		let under = smoothstep( 0.0, 0.1, d );
		// diffuse downwelling light: effective path ~1.2x depth, plus a little in-scattered blue
		let atten = exp( - ( frame.waterAbsorption + frame.waterScattering ) * d * 1.2 ) * ( 1.0 - 0.15 * TW_DEPTH_SHARE ) + float3( 0.0, 0.02, 0.04 ) * exp( d * -0.1 ) * TW_DEPTH_SHARE;
		result = lerp( (float3)(1.0), atten, under );
	}
	return result;
}


// UnderwaterLighting.js:306-326: refracted entry point and depth-dependent jitter.
float3 hookShadowPosition(float3 P, float3 N, float2 pixel) {
    if (P.y >= frame.seaLevel + uwReach()) { return P; }
#if TW_UNDERWATER_LIGHTING == 2
    let m = uwMapLookup(P.xz, true);
    let h = m.height;
    let n = normalize(float3(-m.slope.x, 1.0, -m.slope.y));
#else
    let h = uwMapLookup(P.xz, false).mean;
    let n = float3(0.0, 1.0, 0.0);
#endif
    let d = h - P.y;
    if (d <= 0.0) { return P; }
    let up = -refract(-frame.sunDir, n, 1.0 / 1.333);
    let entry = P + up * (d / max(up.y, 0.15));
    let g = interleavedGradientNoise(pixel + float(frame.frameIndex % 64u) * 5.588238);
    let phi = g * TWO_PI;
    let rad = sqrt(frac(g * 1.618034 + 0.31)) * min(d * 0.05, 0.5);
    return entry + float3(cos(phi), 0.0, sin(phi)) * rad;
}

// Optional: enable long-wave helpers only when needed. Their exact WP1 bake bindings
// collide with uwMap bindings, so the combined hook host must choose a different set
// or define TW_HOST_OWNS_FFT_RESOURCES and provide the three named resources.
#if defined(TW_UNDERWATER_BAKE_HELPERS) && TW_UNDERWATER_BAKE_HELPERS
#ifndef TW_HOST_OWNS_FFT_RESOURCES
#ifndef TW_WAVE_SET
#error TW_WAVE_SET must be remapped when wave helpers and uwMap hooks share a shader
#endif
#include "tw_underwater_wave_bindings.slang"
#endif
#include "tw_surface_attenuation_7ea8f757.slang"
#include "tw_underwater_waves_71bff362.slang"
#endif
#endif

#endif

