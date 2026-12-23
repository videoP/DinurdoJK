// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/FoamTexture.js:13-109; entry points: main; stage: compute.
// FoamTexture; compute; entries: main; upstream label: Foam Pattern

#include "djk_shared/tw_frame.slang"


[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame;
[[vk::binding(1, 0)]] SamplerState smpLinearRepeat;
[[vk::binding(2, 0)]] SamplerState smpLinearClamp;
[[vk::binding(3, 0)]] SamplerState smpLinearMirror;
[[vk::binding(4, 0)]] SamplerState smpAnisoRepeat;
[[vk::binding(5, 0)]] SamplerState smpAnisoClamp;
[[vk::binding(6, 0)]] SamplerState smpAniso4Repeat;
[[vk::binding(7, 0)]] SamplerState smpNearestClamp;
[[vk::binding(8, 0)]] SamplerState smpNearestRepeat;
[[vk::binding(9, 0)]] SamplerComparisonState smpShadow;
[[vk::binding(0, 1)]] [[vk::image_format("rgba16f")]] WTexture2D<float4> foamOut;

float2 hash2( float2 p ) { return frac( sin( float2( dot( p, float2( 127.1, 311.7 ) ), dot( p, float2( 269.5, 183.3 ) ) ) ) * 43758.5453 ); }
// GLSL-style mod (TSL .mod): x - y * floor( x / y )
float2 fmod2( float2 x, float y ) { return x - y * floor( x / y ); }

// periodic worley F1 with jittered cell sizes
float worley( float2 uv, float cells ) {
	let p = uv * cells;
	let ip = floor( p );
	let fp = frac( p );
	var f1 = 8.0;
	for ( var j = -1; j <= 1; j++ ) {
		for ( var i = -1; i <= 1; i++ ) {
			let o = float2( float( i ), float( j ) );
			let cell = fmod2( ip + o, cells );
			let h = hash2( cell );
			let d = length( o + h - fp );
			f1 = min( f1, d );
		}
	}
	return f1;
}

float vnoise( float2 uv, float cells ) {
	let p = uv * cells;
	let i = floor( p );
	let f = frac( p );
	let u = f * f * ( 3.0 - f * 2.0 );
	let a = hash2( fmod2( i, cells ) ).x;
	let b = hash2( fmod2( i + float2( 1.0, 0.0 ), cells ) ).x;
	let c = hash2( fmod2( i + float2( 0.0, 1.0 ), cells ) ).x;
	let d = hash2( fmod2( i + float2( 1.0, 1.0 ), cells ) ).x;
	return lerp( lerp( a, b, u.x ), lerp( c, d, u.x ), u.y );
}

[shader("compute")]
[numthreads(8, 8, 1)]
void main( uint3 gid : SV_DispatchThreadID ) {
	let px = gid.xy;
	let uv = ( (float2)(px) + 0.5 ) / 1024.0;

	// domain warp (organic, flowing shapes)
	let w1 = ( float2( ( ( vnoise( uv, 3.0 ) * 0.5 + vnoise( uv, 6.0 ) * 0.25 + vnoise( uv, 12.0 ) * 0.125 + vnoise( uv, 24.0 ) * 0.0625 ) / 0.9375 ), ( ( vnoise( ( uv + 0.43 ), 3.0 ) * 0.5 + vnoise( ( uv + 0.43 ), 6.0 ) * 0.25 + vnoise( ( uv + 0.43 ), 12.0 ) * 0.125 + vnoise( ( uv + 0.43 ), 24.0 ) * 0.0625 ) / 0.9375 ) ) - 0.5 ) * 0.14;
	let wuv = uv + w1;

	// density: ragged rafts
	let dens = ( ( vnoise( wuv, 4.0 ) * 0.5 + vnoise( wuv, 8.0 ) * 0.25 + vnoise( wuv, 16.0 ) * 0.125 + vnoise( wuv, 32.0 ) * 0.0625 + vnoise( wuv, 64.0 ) * 0.03125 + vnoise( wuv, 128.0 ) * 0.015625 ) / 0.984375 );

	// holes of many sizes punched through the mat (worley, radius varied by noise)
	let holeA = smoothstep( 0.28, 0.12, worley( wuv, 7.0 ) + ( ( ( vnoise( uv, 16.0 ) * 0.5 + vnoise( uv, 32.0 ) * 0.25 + vnoise( uv, 64.0 ) * 0.125 ) / 0.875 ) - 0.5 ) * 0.25 );
	let holeB = smoothstep( 0.30, 0.16, worley( wuv + 0.17, 19.0 ) + ( ( ( vnoise( uv, 32.0 ) * 0.5 + vnoise( uv, 64.0 ) * 0.25 ) / 0.75 ) - 0.5 ) * 0.3 );
	let holeC = smoothstep( 0.32, 0.18, worley( wuv + 0.61, 47.0 ) );
	let holes = clamp( holeA * 0.9 + holeB * 0.7 + holeC * 0.45, 0.0, 1.0 );

	// fine bubbles: small bright dots
	let bub = smoothstep( 0.24, 0.08, worley( uv + 0.33, 140.0 ) ) * 0.8 + smoothstep( 0.2, 0.05, worley( uv + 0.71, 260.0 ) ) * 0.5;

	// streaks (drawn out by flow)
	let suv = float2( uv.x * 1.0, uv.y * 1.0 ) + w1 * 2.0;
	let streak = ( ( vnoise( suv, 12.0 ) * 0.5 + vnoise( suv, 24.0 ) * 0.25 + vnoise( suv, 48.0 ) * 0.125 + vnoise( suv, 96.0 ) * 0.0625 ) / 0.9375 );

	let foam = clamp( dens * 1.35 - holes * 0.55 + bub * 0.08, 0.0, 1.0 );
	let mottle = ( ( vnoise( uv, 2.0 ) * 0.5 + vnoise( uv, 4.0 ) * 0.25 + vnoise( uv, 8.0 ) * 0.125 ) / 0.875 );

	foamOut.Store( int2(px), float4( foam, clamp( bub, 0.0, 1.0 ), mottle, streak ) );
}
