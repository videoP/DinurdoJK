// DJK_ROW_MAJOR
// Underwater.js:228-309, reworked for DinurdoJK. Enable TW_MEDIUM_DEFERRED_DEPS=1 for the real march.
//  - upstream returns the shafts' light and leaves its noise to a temporal upscaler; this returns their
//    contrast against evenly lit water, which stays smooth across depth edges, and Underwater__shaftsResolve
//    averages it over time
//  - a drifting curtain of narrower beams joins the caustic ones, and the haze itself drifts
//  - fish and corals shade the beams
//  - no torch beam: the host has no Tidewater flashlight
// Output: x shafts, y haze (both around 0), w view distance.
#define TW_MEDIUM_LIBRARY_ONLY 1
#include "djk_shared/tw_post_medium.slang"
#if TW_MEDIUM_DEFERRED_DEPS
#include "djk_shared/tw_fish_shadow.slang"
[[vk::binding(19,1)]] Texture2D<float4> fishShadowMap;
[[vk::binding(21,1)]] Texture2D<float4> coralShadowMap;
#endif
float _uwIgn(float2 px) { return frac( frac( dot( px, float2(0.06711056, 0.00583715) ) ) * 52.9829189 ); }

float4 shaftFragment(FSIn vIn) {
	let uv = vIn.uv;
	let ray = underwaterViewRay( uv );
	let dist = max( min( length( ray * ( - underwaterViewZ( _uwDepthAt( uv ) ) ) ), 600.0 ) - underwaterParams.lensDistance * length( ray ), 0.0 );
	var beams = 0.0;
	var haze = 0.0;
#if TW_MEDIUM_DEFERRED_DEPS
	let dir = underwaterWorldDir( uv );
	let surface = waterQueryCameraState().x;
	let sigT3 = frame.waterAbsorption + frame.waterScattering;
	let sigT = ( sigT3.y + sigT3.z ) * 0.5; // red is gone within metres
	let Ls = - refract( - frame.sunDir, float3(0.0, 1.0, 0.0), 1.0 / UW_IOR ); // toward the sun, underwater
	let mu = max( Ls.y, 0.15 );
	let maxD = min( dist, UW_MARCH_M );
	let steps = 18;
	let jitter = _uwIgn( vIn.pos.xy + underwaterParams.noiseFrame * 5.588238 );
	// gusts / slicks vary over hundreds of metres: one sample for the whole march
	let detK = causticsDetailK( underwaterParams.camPos.xz + dir.xz * ( min( maxD, 22.0 ) * 0.5 ) );
	let t = frame.time;
	let withBeams = underwaterParams.shafts > 0.0;
	let withHaze = underwaterParams.murk > 0.0;
	var litSum = 1e-6;
	var seenSum = 1e-6;
	for ( var i = 0; i < steps; i++ ) {
		// short steps near the eye, where the beams are narrow on screen
		let u = ( float( i ) + jitter ) / float( steps );
		let s = u * u * maxD;
		let ds = u * maxD;
		let p = underwaterParams.camPos + dir * s;
		let z = max( surface - p.y, 0.01 );
		let seen = exp( - sigT * s ) * ds;
		if ( withBeams ) {
			let lit = seen * exp( - sigT * z / mu );
			// where this point's sunlight came through the surface: constant along a beam
			let entry = p.xz + Ls.xz * ( z / mu );
			let caus = causticsSampleShaft( p, z, 2.5, detK ).y;
			let n = seaDetailLoad( entry / 11.0 + t * float2(0.019, 0.011) ).x * 0.55
				+ seaDetailLoad( entry / 6.5 - t * float2(0.023, -0.017) ).y * 0.45;
			// scaled by the curve's measured mean (0.37), so it adds contrast and no overall light
			let curtain = smoothstep( 0.42, 0.72, n ) * 2.7;
			let beam = caus + ( curtain - 1.0 ) * 0.9 * smoothstep( 0.0, 0.6, z ) * exp( z * -0.03 );
			let open = ( 1.0 - twFishShadow( fishShadowMap, underwaterParams.fishAt, underwaterParams.fishSlope, p ) )
				* ( 1.0 - twCoralShadowCoarse( coralShadowMap, underwaterParams.coralAt, underwaterParams.coralSlope, p ) );
			beams += ( beam * open - 1.0 ) * lit;
			litSum += lit;
		}
		if ( withHaze ) {
			// two layers of cloudy water sliding past each other, sheared with depth so they are not columns
			let a = seaDetailLoad( p.xz / 40.0 + p.y * float2(0.021, 0.013) + t * float2(0.009, 0.005) ).x;
			let b = seaDetailLoad( p.xz / 22.0 - p.y * float2(0.034, -0.027) - t * float2(0.012, 0.008) ).y;
			haze += clamp( ( a * 0.6 + b * 0.4 - 0.525 ) * 4.0, -1.0, 1.0 ) * seen;
			seenSum += seen;
		}
	}
	beams /= litSum;
	haze /= seenSum;
#endif
	return float4(beams, haze, 0.0, dist);
}

[shader("fragment")] float4 fs_shafts(FSIn v) : SV_Target0 { return shaftFragment(v); }
