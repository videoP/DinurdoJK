// DJK_ROW_MAJOR
// AirHaze.js: WP14, moon/clouds/terrain disabled.
#include "djk_shared/tw_haze_common.slang"
[[vk::binding(7,1)]] Texture2D<float4> hzCur;
[[vk::binding(8,1)]] Texture2D<float4> hzPrev;
float4 fragment(FSIn vIn) {
	let size = (int2)(twDimensions(hzCur));
	let p = (int2)(vIn.pos.xy);
	let cur = hzCur.Load(int3(p, 0));
	var twOut = cur;
	if ( hazeParams.histValid > 0.5 ) {
		var lo = cur.xy; var hi = cur.xy;
		for ( var k = 0; k < 9; k++ ) {
			let s = hzCur.Load(int3(clamp( p + int2(k % 3 - 1, k / 3 - 1), (int2)(0), size - 1 ), 0)).xy;
			lo = min( lo, s ); hi = max( hi, s );
		}
		let R = hazeRay( vIn.uv );
		let world = underwaterParams.camPos + R.dir * cur.z;
		let clip = mul(float4(world, 1.0), frame.prevViewProjNoJitter);
		if ( clip.w > 1e-4 ) {
			let puv = clip.xy / clip.w * float2(0.5, -0.5) + 0.5;
			if ( all( puv >= (float2)(0.0) ) && all( puv <= (float2)(1.0) ) ) {
				let prev = hzPrev.SampleLevel(smpLinearClamp, puv, 0.0);
				let expect = length( world - frame.prevCameraPos );
				if ( abs( prev.z - expect ) < expect * 0.05 + 0.3 ) {
					twOut = float4(lerp( clamp( prev.xy, lo, hi ), cur.xy, 0.12 ), cur.z, 1.0);
				}
			}
		}
	}
	return twOut;
}

[shader("fragment")] float4 fs(FSIn v):SV_Target0 { return fragment(v); }
