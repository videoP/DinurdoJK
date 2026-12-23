// DJK_ROW_MAJOR
// AirHaze.js: WP14, moon/terrain disabled. Clouds: the client's shadow map (tw_cloud_shadow.slang).
#include "djk_shared/tw_haze_common.slang"
#include "djk_shared/tw_haze_csm.slang"
[[vk::binding(1,0)]] SamplerState smpLinearRepeat;
#include "djk_shared/tw_cloud_shadow.slang"
float4 fragment(FSIn vIn) {
	let uv = vIn.uv;
	let R = hazeRay( uv );
	var twOut = float4(0.0, 0.0, R.dist, 1.0);
	if ( hazeParams.enabled > 0.5 && frame.cameraUnderwater < 0.5 && hazeParams.shafts > 0.0 ) {
		let cam = underwaterParams.camPos;
		let tMax = min( R.dist, 2500.0 );
		// interleaved gradient noise, decorrelated per frame (golden ratio sequence)
		let jitter = frac( interleavedGradientNoise( vIn.pos.xy ) + hazeParams.frame * 0.61803398875 );
		let sigM = HZ_MARINE_SIGMA * hazeParams.density;
		let sigA = HZ_AEROSOL_SIGMA * hazeParams.density;
		var lit = 0.0; var allScatter = 0.0; var tau = 0.0; var tPrev = 0.0;
		// the ray in each cascade's light space is linear in t: its end points, once
		let fwd = - float3(frame.view[ 0 ][ 2 ], frame.view[ 1 ][ 2 ], frame.view[ 2 ][ 2 ]);
		float4 sc0[4]; float4 scd[4];
		if (hazeParams.csmEnabled > 0.5) {
			for ( var c = 0; c < 4; c++ ) {
				sc0[ c ] = hazeShadowClip(cam,c,1.0);
				scd[ c ] = hazeShadowClip(R.dir,c,0.0);
			}
		}
		for ( var i = 0; i < 16; i++ ) {
			// quadratic spacing: dense near the camera (palm and pier shafts), sparse far out (clouds, hills)
			let u = ( float( i ) + jitter ) / 16.0;
			let t = u * u * tMax;
			let dt = u * 0.125 * tMax;
			let P = cam + R.dir * t;
			let h = max( P.y - frame.seaLevel, 0.0 );
			let sig = exp( h / - HZ_MARINE_H ) * sigM + exp( h / - HZ_AEROSOL_H ) * sigA;
			tau += sig * ( t - tPrev );
			tPrev = t;
			let Tr = exp( - tau );
			let w = sig * Tr * dt;
			// sunShadowHard( P ) with the hoisted light-space ray
			var v = 1.0;
			if ( hazeParams.csmEnabled > 0.5 ) {
				let c = shadowCascadeOf( dot( P - frame.cameraPos, fwd ) );
				if ( c >= 0 ) {
					let sc = sc0[ c ] + scd[ c ] * t;
					v = twHazeHardClip(sc,c);
				}
			}
			// hazeVisibilityRest: the clouds, only where light is left
			if ( v > 0.0 ) { v *= twCloudShadowFast( P ); }
			lit += w * v;
			allScatter += w;
		}
		// The lit share of the in-scatter (0..1) and the ratio of the marched in-scatter to its exact
		// value over this ray: both smooth across depth edges, unlike the in-scatter itself, which
		// grows with the distance (see the composite)
		let exact = hazeInScatter( max( cam.y - frame.seaLevel, 0.0 ), R.dir.y, tMax );
		twOut = float4(lit / max( allScatter, 1e-12 ), allScatter / max( exact, 1e-12 ), R.dist, 1.0);
	}
	return twOut;
}

[shader("fragment")] float4 fs(FSIn v):SV_Target0 { return fragment(v); }
