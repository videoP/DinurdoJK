// DJK_ROW_MAJOR
// AirHaze.js: WP14, moon/clouds/terrain disabled.
#include "djk_shared/tw_haze_common.slang"
float4 fragment(FSIn vIn) {
	var twOut = (float4)(0.0);
	if ( hazeParams.ssFade > 0.001 ) {
		let uv = vIn.uv;
		let dir = underwaterWorldDir( uv );
#if TW_HZ_CLOUDS
		let cloudT = cloudsSunTransmittance( cloudsSampleView( dir ).a );
#else
		let cloudT = 1.0;
#endif
		let d = hazeDepthAt(uv);
		let c = dot( dir, frame.sunDir );
		let glow = exp( ( c - 1.0 ) * 600.0 ) + exp( ( c - 1.0 ) * 50.0 ) * 0.25;
		twOut = float4(twSelect( 0.0, glow * cloudT, hazeIsSky(d) ), 0.0, 0.0, 1.0);
	}
	return twOut;
}

[shader("fragment")] float4 fs(FSIn v):SV_Target0 { return fragment(v); }
