#define TW_HAZE_BLUR 1
// DJK_ROW_MAJOR
// AirHaze.js: WP14, moon/clouds/terrain disabled.
#include "djk_shared/tw_haze_common.slang"
[[vk::binding(7,1)]] Texture2D<float4> hzSrc;
float4 fragment(FSIn vIn) {
	var twOut = (float4)(0.0);
	if ( hazeParams.ssFade > 0.001 ) {
		let uv = vIn.uv;
		let step = ( hazeParams.sunUV - uv ) * 0.11875;
		// taps shifted by a per pixel, per frame fraction of a step: the fixed taps drew hard radial
		// streaks through cloud gaps and foliage; jittered, the temporal resolve blends them
		// (centred on 0: the average over frames keeps the fixed taps' result)
		let jit = frac( interleavedGradientNoise( vIn.pos.xy ) + hazeParams.frame * 0.61803398875 + 0.0 ) - 0.5;
		var acc = 0.0;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(0.0+jit), 0.0).r * 1.0;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(1.0+jit), 0.0).r * 0.9;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(2.0+jit), 0.0).r * 0.81;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(3.0+jit), 0.0).r * 0.7290000000000001;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(4.0+jit), 0.0).r * 0.6561;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(5.0+jit), 0.0).r * 0.5904900000000001;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(6.0+jit), 0.0).r * 0.531441;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(7.0+jit), 0.0).r * 0.4782969000000001;
		twOut = float4(acc / 5.6953279000000006, 0.0, 0.0, 1.0);
	}
	return twOut;
}

[shader("fragment")] float4 fs(FSIn v):SV_Target0 { return fragment(v); }
