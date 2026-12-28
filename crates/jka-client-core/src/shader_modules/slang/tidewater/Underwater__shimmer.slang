// DJK_ROW_MAJOR
// The underwater shimmer (HL2's effects/water_warp01; ocean/water_medium.slang has it for the other waters):
// a scrolling normal, bend and blur, over the picture Underwater__tidewater_composite has finished.
// underwaterParams.shimmer: x strength (1 = HL2), y metres from the eye where it is full (0 = everywhere).
#define TW_MEDIUM_LIBRARY_ONLY 1
#include "djk_shared/tw_post_medium.slang"
[[vk::binding(14,1)]] Texture2D<float4> shimmerSmall;
[[vk::binding(16,1)]] Texture2D<float4> shimmerScene;
[[vk::binding(20,1)]] Texture2DArray<float4> shimmerNormals;

// None in the nearer half of the distance.
float shimmerRamp(float2 uv) {
	let end = underwaterParams.shimmer.y;
	if ( end <= 0.0 ) { return 1.0; }
	let at = clamp( uv, (float2)(0.0), (float2)(0.9999) );
	return smoothstep( 0.5 * end, end, length( underwaterViewRay( at ) ) * - underwaterViewZ( _uwDepthAt( at ) ) );
}

// _rt_PowerOfTwoFB, weighted by the ramp so that the blur never spreads a near object's colour.
[shader("fragment")] float4 fs_small(FSIn v) : SV_Target0 {
	let size = (float2)(twDimensions(shimmerScene));
	let source = v.uv * size - 0.5;
	let base = floor( source );
	let w = source - base;
	var sum = (float4)(0.0);
	for ( var k = 0; k < 4; k++ ) {
		let o = float2( float( k & 1 ), float( k >> 1 ) );
		let p = clamp( base + o, (float2)(0.0), size - 1.0 );
		let share = lerp( 1.0 - w.x, w.x, o.x ) * lerp( 1.0 - w.y, w.y, o.y );
		let ramp = shimmerRamp( ( p + 0.5 ) / size ) * share;
		sum += float4( shimmerScene.Load(int3((int2)(p), 0)).rgb * ramp, ramp );
	}
	return sum;
}

[shader("fragment")] float4 fs_shimmer(FSIn v) : SV_Target0 {
	let uv = v.uv;
	let strength = underwaterParams.shimmer.x;
	let here = shimmerRamp( uv );
	if ( here <= 0.0 ) { discard; }
	let bump = uv + (float2)(0.70710678) * ( 0.1 * frame.time );
	uint width, height, layers;
	shimmerNormals.GetDimensions(width, height, layers);
	let normal = shimmerNormals.Sample(smpLinearRepeat, float3(bump, float(layers - 1u)));
	let offset = ( normal.xy * 2.0 - 1.0 ) * ( normal.a * 0.04 * strength );
	// bend no more than the pixel being bent to: nothing near is pulled over what is behind it
	let ramp = min( here, shimmerRamp( uv + offset ) );
	let at = uv + offset * ramp;
	let b = 1.0 / 512.0;
	let h = 0.5 / 512.0;
	var soft = shimmerSmall.SampleLevel(smpLinearClamp, at - float2(h, h), 0.0) * 0.4444444;
	soft += shimmerSmall.SampleLevel(smpLinearClamp, at + float2(b, -h), 0.0) * 0.2222222;
	soft += shimmerSmall.SampleLevel(smpLinearClamp, at + float2(-h, b), 0.0) * 0.2222222;
	soft += shimmerSmall.SampleLevel(smpLinearClamp, at + float2(b, b), 0.0) * 0.1111111;
	let amount = twSelect( 0.0, strength * ramp, soft.a >= 0.001 );
	var result = lerp( shimmerScene.SampleLevel(smpLinearClamp, at, 0.0).rgb, soft.rgb / max( soft.a, 0.001 ), amount );
	// the blur also evens out the composite's dither
	if ( underwaterParams.dither > 0.5 ) { result = underwaterDither( result, v.pos.xy ); }
	return float4(result, 1.0);
}
