// DJK_ROW_MAJOR
// Averages Underwater__shafts over time, as AirHaze__temporal does for the haze above water.
#define TW_MEDIUM_LIBRARY_ONLY 1
#include "djk_shared/tw_post_medium.slang"
[[vk::binding(14,1)]] Texture2D<float4> shaftNow;
[[vk::binding(15,1)]] Texture2D<float4> shaftBefore;

float4 resolveShafts(FSIn vIn) {
	let size = (int2)(twDimensions(shaftNow));
	let p = (int2)(vIn.pos.xy);
	let now = shaftNow.Load(int3(p, 0));
	var mean = (float2)(0.0);
	var square = (float2)(0.0);
	for ( var k = 0; k < 9; k++ ) {
		let s = shaftNow.Load(int3(clamp( p + int2(k % 3 - 1, k / 3 - 1), (int2)(0), size - 1 ), 0)).xy;
		mean += s;
		square += s * s;
	}
	mean /= 9.0;
	if ( underwaterParams.history < 1.0 ) {
		let dir = underwaterWorldDir( vIn.uv );
		// the water in between has no one distance: follow the part that dominates the march
		let clip = mul(float4(underwaterParams.camPos + dir * min( now.w, 8.0 ), 1.0), frame.prevViewProjNoJitter);
		if ( clip.w > 1e-4 ) {
			let uv = clip.xy / clip.w * float2(0.5, -0.5) + 0.5;
			if ( all( uv >= (float2)(0.0) ) && all( uv <= (float2)(1.0) ) ) {
				let before = shaftBefore.SampleLevel(smpLinearClamp, uv, 0.0);
				let expected = min( length( underwaterParams.camPos + dir * now.w - frame.prevCameraPos ), UW_MARCH_M );
				if ( abs( min( before.w, UW_MARCH_M ) - expected ) < expected * 0.15 + 0.4 ) {
					let spread = sqrt( max( square / 9.0 - mean * mean, (float2)(0.0) ) ) * 1.5 + 0.02;
					return float4(lerp( clamp( before.xy, mean - spread, mean + spread ), now.xy, underwaterParams.history ), 0.0, now.w);
				}
			}
		}
	}
	return float4(mean, 0.0, now.w);
}

[shader("fragment")] float4 fs_resolve(FSIn v) : SV_Target0 { return resolveShafts(v); }
