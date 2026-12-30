// DJK_ROW_MAJOR
// AirHaze.js: WP14, moon/clouds/terrain disabled.
#include "djk_shared/tw_haze_common.slang"
#define TW_ROOM_LIGHT 0
#include "djk_shared/tw_client_djk_water.slang"
float3 atmosphereSkyLuminance(float3 dir) { return twEnvRadiance(normalize(dir),0.0); }
[[vk::binding(7,1)]] Texture2D<float4> hazeLow;
[[vk::binding(8,1)]] Texture2D<float4> hazeSS;
[[vk::binding(9,1)]] Texture2D<float4> hazeMedium;
[[vk::binding(10,1)]] Texture2D<float4> hazeScene;
// c: the scene colour at uv. Returns the hazed colour.
//   geometry: c T + (1 - T) fog (1 - fSun (1 - h)) + (1 - h) E p(θ) lit - h fSun fog (all - lit)
//   sky:      c - fSun fog (all - lit)
// fog: sky radiance just above the horizon in the view direction; fSun: its sunlit share (phase
// weighted); lit / all: shadowed / unshadowed in-scatter depth from the march; h: 0 near the
// camera (explicit, shadowed sun single scattering: bright shafts) -> 1 far away and for the sky
// (only the shadowed share of the sky-coloured haze is removed: consistent with the sky)
float4 hazeApply(float2 uv, float4 c) {
	var twOut = c.rgb;
	let isActive = hazeParams.enabled > 0.5 && frame.cameraUnderwater < 0.5;
	if ( isActive ) {
		var inAir = 1.0;
		if ( hazeParams.hasMedium > 0.5 ) {
			let ms = (int2)(twDimensions(hazeMedium));
			inAir = twSelect( 1.0, 0.0, hazeMedium.Load(int3(clamp( (int2)(uv * (float2)(ms)), (int2)(0), ms - 1 ), 0)).r > 0.5 );
		}
		if ( inAir > 0.5 ) {
			let R = hazeRay( uv );
			let dist = R.dist; let dir = R.dir; let sky = R.sky;
			let camH = max( underwaterParams.camPos.y - frame.seaLevel, 0.0 );

			// the haze looks like the sky just above the horizon in this direction
			let vh = normalize( float3(dir.x, max( dir.y, 0.02 ), dir.z) );
			var fog = atmosphereSkyLuminance( vh );
#if TW_HZ_MOON
			fog += skyMoonSky( vh );
#endif

			// sun (moon) light scattered toward the eye, and its share of the haze radiance
			let Ep = frame.sunColor * hazePhase( dot( dir, frame.sunDir ) );
			let eL = luminance( Ep );
			let fSun = eL / ( eL + luminance( twSkyIrradiance() ) + 1e-5 ) * min( hazeParams.shafts, 1.0 );
			let h = twSelect( smoothstep( 0.0, HZ_NEAR, dist ), 1.0, sky );

			// ---- aerial perspective / marine haze on geometry (the water surface included)
			if ( ! sky ) {
				let tau = ( hazeLayerDepth( HZ_MARINE_SIGMA, HZ_MARINE_H, camH, dir.y, dist ) + hazeLayerDepth( HZ_AEROSOL_SIGMA, HZ_AEROSOL_H, camH, dir.y, dist ) ) * hazeParams.density;
				let T = exp( - tau );
				twOut = twOut * T + fog * ( 1.0 - T ) * ( 1.0 - fSun * ( 1.0 - h ) );
			}

			// ---- sun shafts: depth-aware upsample of the half resolution march
			if ( hazeParams.shafts > 0.0 ) {
				let ls = (int2)(twDimensions(hazeLow));
				let pa = uv * (float2)(ls) - 0.5;
				let i0 = floor( pa );
				let fr = pa - i0;
				var acc = (float2)(0.0);
				var wSum = 1e-6;
				for ( var k = 0; k < 4; k++ ) {
					let o = int2(k & 1, k >> 1u);
					let s = hazeLow.Load(int3(clamp( (int2)(i0) + o, (int2)(0), ls - 1 ), 0));
					let wb = twSelect( 1.0 - fr.x, fr.x, o.x == 1 ) * twSelect( 1.0 - fr.y, fr.y, o.y == 1 );
					let rel = abs( s.z - dist ) / max( dist, 0.5 );
					let wd = 1.0 / pow2( rel * 10.0 + 1.0 );
					let wt = wb * wd + 1e-5;
					acc += s.xy * wt;
					wSum += wt;
				}
				// The upsample carries the lit share of the in-scatter and the march's ratio to the exact
				// in-scatter; the exact in-scatter is then taken over this pixel's own ray. Upsampling the
				// in-scatter itself gave a thin frond in front of the low sun, whose half resolution
				// neighbours all lie far behind it, their long rays' in-scatter: bright, flickering specks.
				let sh = acc / wSum;
				let allScatter = sh.y * hazeInScatter( camH, dir.y, min( dist, 2500.0 ) );
				let lit = sat( sh.x ) * allScatter;
				let near = Ep * lit * ( 1.0 - h ) * hazeParams.shafts;
				let deficit = fog * fSun * ( allScatter - lit ) * h;
				twOut = max( twOut + near - deficit, (float3)(0.0) );
			}

			// ---- screen-space god rays: sun colour x phase x the near air's haze depth
			if ( hazeParams.ssFade > 0.001 ) {
				let rays = hazeSS.SampleLevel(smpLinearClamp, uv, 0.0).r;
				let k = 1.0 - exp( - HZ_MARINE_SIGMA * 300.0 * hazeParams.density );
				twOut += Ep * rays * k * hazeParams.shafts * hazeParams.ssFade * 3.5;
			}
		}
	}
	return float4(twOut, c.a);
}

[shader("fragment")] float4 fs(FSIn v):SV_Target0 { return hazeApply(v.uv,hazeScene.SampleLevel(smpLinearClamp,v.uv,0.0)); }
