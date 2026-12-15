#define TW_HAZE_BLUR 1
// DJK_ROW_MAJOR
// AirHaze.js: WP14, moon/clouds/terrain disabled.
#include "djk_shared/tw_haze_common.slang"
[[vk::binding(7,1)]] Texture2D<float4> hzSrc;
float4 fragment(FSIn vIn) {
	var twOut = (float4)(0.0);
	if ( hazeParams.ssFade > 0.001 ) {
		let uv = vIn.uv;
		let step = ( hazeParams.sunUV - uv ) * 0.01484375;
		// taps shifted by a per pixel, per frame fraction of a step: the fixed taps drew hard radial
		// streaks through cloud gaps and foliage; jittered, the temporal resolve blends them
		// (centred on 0: the average over frames keeps the fixed taps' result)
		let jit = frac( interleavedGradientNoise( vIn.pos.xy ) + hazeParams.frame * 0.61803398875 + 0.37 ) - 0.5;
		var acc = 0.0;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(0.0+jit), 0.0).r * 1.0;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(1.0+jit), 0.0).r * 0.97;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(2.0+jit), 0.0).r * 0.9409;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(3.0+jit), 0.0).r * 0.912673;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(4.0+jit), 0.0).r * 0.8852928099999999;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(5.0+jit), 0.0).r * 0.8587340256999999;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(6.0+jit), 0.0).r * 0.8329720049289998;
		acc += hzSrc.SampleLevel(smpLinearClamp, uv+step*(7.0+jit), 0.0).r * 0.8079828447811298;
		twOut = float4(acc / 7.208554685410129, 0.0, 0.0, 1.0);
	}
	return twOut;
}

[shader("fragment")] float4 fs(FSIn v):SV_Target0 { return fragment(v); }
