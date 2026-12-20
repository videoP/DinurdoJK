// DJK_ROW_MAJOR
// Underwater.js:313-430. Separate alternative to the existing Godot composite.
#define TW_MEDIUM_LIBRARY_ONLY 1
#include "djk_shared/tw_post_medium.slang"
#include "djk_shared/tw_sky_irradiance.slang"
[[vk::binding(17,1)]] Texture2D<float4> twPostSkyAtlas;
[[vk::binding(18,1)]] ConstantBuffer<TwSkyEnvironment> twPostSkyEnv;
#include "djk_shared/tw_post_sky.slang"
[[vk::binding(14,1)]] Texture2D<float4> underwaterMediumTex;
[[vk::binding(15,1)]] Texture2D<float4> underwaterShaftTex;
// Exact integration: define TW_POST_SCENE_CALLBACK and supply PostFX-equivalent function.
#if TW_POST_SCENE_CALLBACK
float3 postSceneSample(float2 uv);
#else
// Standalone texture adapter; precomposing AO/haze changes filtering at displaced UVs.
[[vk::binding(16,1)]] Texture2D<float4> postScene;
float3 postSceneSample(float2 uv) { return postScene.SampleLevel(smpLinearClamp,uv,0.0).rgb; }
#endif
// DinurdoJK: fog distance. The scene colour is already MSAA-resolved, so a silhouette pixel holds
// background colour too; fogging it at the nearest sample (_uwDepthAt) leaves a bright outline.
// Take the farthest sample (reversed depth: the minimum).
float _uwFogDepthAt(float2 uv) {
#if TW_DEPTH_SAMPLES > 1
	uint w, h, n;
	underwaterDepth.GetDimensions( w, h, n );
	let p = (int2)(clamp( uv, (float2)(0.0), (float2)(0.9999) ) * float2( float( w ), float( h ) ));
	var d = 1.0;
	for ( var i = 0; i < TW_DEPTH_SAMPLES; i++ ) { d = min( d, underwaterDepth.Load( p, i ) ); }
	return d;
#else
	return _uwDepthAt( uv );
#endif
}
float _uwMed(int2 pc, int dy, int2 mSize) {
	return underwaterMediumTex.Load(int3(int2(pc.x, clamp( pc.y + dy, 0, mSize.y - 1 )), 0)).r;
}

float3 _uwLit(float m, float3 sigT, float zc, float dirY, float dist) {
	let a = sigT * zc / m;
	let kk = sigT * ( 1.0 - dirY / m );
	let e0 = exp( - a );
	let e1 = exp( - max( a + kk * dist, (float3)(0.0) ) );
	return twSelect( ( e0 - e1 ) / kk, e0 * dist, abs( kk ) < (float3)(1e-4) );
}

// pixel: fragment coordinate of the composite (screenCoordinate)
float4 underwaterComposite(float2 uv, float2 pixel, float3 skyIrradiance) {
	let mSize = (int2)(twDimensions(underwaterMediumTex));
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

	// ---- meniscus band: rounded water edge acting like a cylindrical lens; samples are pushed
	// away from the line on both sides
	let bandW = underwaterParams.band;
	let tBand = clamp( lineDist / bandW, 0.0, 1.0 );
	let bendPx = tBand * sqrt( max( 1.0 - tBand * tBand, 0.0 ) ) * bandW * 0.8;
	let uvB = uv - float2(0.0, lineDir * bendPx / float( mSize.y ));
	let base = postSceneSample( uvB );

	var result = base;

	if ( under && underwaterParams.enabled > 0.5 ) {
		// scene distance along this pixel
		let d = _uwFogDepthAt( uv );
		let vz = underwaterViewZ( d );
		let ray = underwaterViewRay( uv );
		// the water between the eye and the lens is clipped away: the medium starts at the lens
		let dist = max( min( length( ray * ( - vz ) ), 600.0 ) - underwaterParams.lensDistance * length( ray ), 0.0 );
		let dir = underwaterWorldDir( uv );

		let st = waterQueryCameraState();
		let zc = max( st.x - underwaterParams.camPos.y, 0.0 ); // camera depth below the surface
		let sigA = frame.waterAbsorption;
		let sigS = frame.waterScattering;
		let sigT = sigA + sigS;

		let Ls = - refract( - frame.sunDir, float3(0.0, 1.0, 0.0), 1.0 / UW_IOR ); // toward the sun, underwater
		let mu = max( Ls.y, 0.15 );
		let cosPh = dot( dir, Ls );
		let g = 0.85;
		let phase = ( 1.0 - g * g ) / ( 4.0 * PI ) / pow( max( 1.0 + g * g - cosPh * 2.0 * g, 1e-4 ), 1.5 ) * 0.75 + 0.25 / ( 4.0 * PI );

		// light arriving at depth z: E0 exp(-sigT z / m); along the ray z(s) = zc - dir.y s, seen through
		// exp(-sigT s). The in-scatter integral is (exp(-a) - exp(-(a + k d))) / k with a = sigT zc / m
		// and k = sigT (1 - dir.y / m): both exponents stay <= 0 while the ray is in the water, so it
		// can't overflow looking up through deep water (exp(-a) (1 - exp(-k d)) / k does, and the
		// Inf / NaN would stick in the TAA history)
		let sunE = frame.sunColor * 0.96;
		let ambE = skyIrradiance * PI * 0.9;

		let bb = sigS * 0.035;
		let msAlb = bb * 1.3 / ( sigA + bb );
		let inSun = sunE * ( sigS * phase + msAlb * sigT * ( 1.0 / PI ) ) * _uwLit( mu, sigT, zc, dir.y, dist );
		let inAmb = ambE * ( sigS * ( 1.0 / ( 4.0 * PI ) ) + msAlb * sigT * ( 1.0 / PI ) ) * _uwLit( 0.8, sigT, zc, dir.y, dist );

		// caustic light shafts and the torch beam: the half resolution march (underwaterShafts), depth-aware
		// upsampled (bilinear weights times the view distance similarity)
		var extra = (float3)(0.0);
		if ( underwaterParams.hasShafts > 0.5 ) {
			let ls = (int2)(twDimensions(underwaterShaftTex));
			let pa = uv * (float2)(ls) - 0.5;
			let q0 = floor( pa );
			let fr = pa - q0;
			var acc = (float3)(0.0);
			var wSum = 1e-6;
			for ( var k = 0; k < 4; k++ ) {
				let o = int2(k & 1, k >> 1u);
				let sm = underwaterShaftTex.Load(int3(clamp( (int2)(q0) + o, (int2)(0), ls - 1 ), 0));
				let wb = twSelect( 1.0 - fr.x, fr.x, o.x == 1 ) * twSelect( 1.0 - fr.y, fr.y, o.y == 1 );
				let rel = abs( sm.w - dist ) / max( dist, 0.5 );
				let wt = wb / pow2( rel * 10.0 + 1.0 ) + 1e-5;
				acc += sm.rgb * wt;
				wSum += wt;
			}
			extra = acc / wSum;
		}

		let T = exp( - sigT * dist );
		// r_tidewaterFrozen: everything below lit through the slush (the water's own shader undoes it for the cover)
		result = ( base * T + inSun + inAmb + extra ) * underwaterParams.iceLight;
	}

	// meniscus contact line and bright rim
	let line = smoothstep( 2.0, 0.0, lineDist );
	let rim = smoothstep( bandW, bandW * 0.4, lineDist ) * smoothstep( 0.5, 2.5, lineDist );
	let withLine = result * ( 1.0 - line * 0.55 ) + rim * 0.15 * ( skyIrradiance * 2.5 + frame.sunColor * 0.02 );
	return float4(withLine, 1.0);
}

// Only three vertices fetch the filtered sky; no per-pixel atlas sampling.
struct SkyFSIn { float4 pos : SV_Position; [[vk::location(0)]] float2 uv : TEXCOORD0; [[vk::location(1)]] nointerpolation float3 sky : TEXCOORD1; };
[shader("vertex")] SkyFSIn vs_sky(uint i : SV_VulkanVertexID) {
    let p = float2(float((i << 1u) & 2u), float(i & 2u));
    SkyFSIn o = {}; o.pos = float4(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = float2(p.x, 1.0 - p.y); o.sky = twPostSkyIrradiance(); return o;
}
[shader("fragment")] float4 fs_tidewater(SkyFSIn v) : SV_Target0 { return underwaterComposite(v.uv,v.pos.xy,v.sky); }
