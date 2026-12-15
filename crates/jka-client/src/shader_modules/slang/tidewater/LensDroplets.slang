// DJK_ROW_MAJOR
// LensDroplets.js:68-157. Final-image adapter, after TAA and bloom.
#include "djk_shared/tw_wgsl_compat.slang"
#include "djk_shared/tw_post_fullscreen.slang"
struct LensParams { float wet; float age; float seed; float aspect; };
[[vk::binding(2,0)]] SamplerState smpLinearClamp;
[[vk::binding(0,1)]] ConstantBuffer<LensParams> lensParams;
[[vk::binding(1,1)]] Texture2D<float4> lensSharpTex;
[[vk::binding(2,1)]] Texture2D<float4> lensBlurredTex;
float3 lensSharp(float2 uv) { return lensSharpTex.SampleLevel(smpLinearClamp,uv,0.0).rgb; }
float3 lensBlurred(float2 uv) { return lensBlurredTex.SampleLevel(smpLinearClamp,uv,0.0).rgb; }
// integer hash (pcg2d) of the float bits: no transcendentals (18 cells x 2 hashes per pixel)
float2 lensHash2(float2 p) {
	var v = asuint(p) * 1664525u + 1013904223u;
	v.x += v.y * 1664525u; v.y += v.x * 1664525u;
	v = v ^ ( v >> (uint2)(16u) );
	v.x += v.y * 1664525u; v.y += v.x * 1664525u;
	v = v ^ ( v >> (uint2)(16u) );
	return (float2)(v >> (uint2)(8u)) / 16777216.0;
}

struct LensAcc { float2 n2; float cover; float trail; };

// one layer of droplets (clinging, or sliding: heavy drops that start sliding after a delay)
void lensLayer(float2 p, float cell, float rMin, float rMax, float density, bool slide, inout LensAcc acc) {
	let wet = lensParams.wet; let age = lensParams.age; let seed = lensParams.seed;
	let c0 = floor( p / cell );
	for ( var j = -1; j <= 1; j++ ) {
		for ( var i = -1; i <= 1; i++ ) {
			let c = c0 + float2(float( i ), float( j ));
			let h = lensHash2( c + seed );
			// no drop in this cell: it adds nothing (skip the outline math, most cells are empty)
			if ( h.x >= density ) { continue; }
			let h2 = lensHash2( c + seed + 17.3 );
			var center = ( c + ( (float2)(0.2) + h2 * 0.6 ) ) * cell;
			// evaporation shrinks drops; big ones last longer
			let life = clamp( wet * 1.6 - h2.y * 0.6, 0.0, 1.0 );
			let r = lerp( rMin, rMax, h.y * h.y ) * sqrt( life );
			if ( slide ) {
				// heavy drops start sliding after a delay and accelerate
				let t0 = h2.x * 3.0 + 0.4;
				let s = max( age - t0, 0.0 );
				let dy = s * s * ( r * 3.5 );
				center.y += dy;
				// wet streak above a sliding drop
				let dxT = abs( p.x - center.x );
				let above = center.y - p.y;
				let tr = smoothstep( r * 0.45, 0.0, dxT ) * smoothstep( 0.0, 0.01, above ) * smoothstep( dy + 0.01, 0.0, above );
				acc.trail = max( acc.trail, tr * life );
			}
			// irregular outline: a few lobes, sliding drops stretched vertically
			let d = ( p - center ) * float2(1.0, twSelect( 1.0, 0.8, slide ));
			// outside the largest outline (wobble <= 1.18): no coverage, skip the lobes
			let rB = max( r * 1.18, 1e-4 );
			if ( dot( d, d ) >= rB * rB ) { continue; }
			let ang = atan2( d.y, d.x );
			let wobble = 1.0 + sin( ang * 3.0 + h.x * 40.0 ) * 0.12 + sin( ang * 5.0 + h2.y * 30.0 ) * 0.06;
			let q = d / max( r * wobble, 1e-4 );
			let rq = dot( q, q );
			let a = smoothstep( 1.0, 0.7, rq );
			if ( a > acc.cover ) {
				acc.n2 = q;
				acc.cover = a;
			}
		}
	}
}

float3 lensDroplets(float2 uv) {
	var col = lensSharp( uv );
	let wet = lensParams.wet;
	if ( wet > 0.001 ) {
		let aspect = lensParams.aspect;
		let p = float2(uv.x * aspect, uv.y); // y grows downward on screen

		// ---- droplets (two layers: clinging small drops, sliding large drops)
		LensAcc acc;
		acc.n2 = (float2)(0.0); // droplet normal (xy) of the drop covering this pixel
		acc.cover = 0.0; // soft coverage (drops are twOut of focus)
		acc.trail = 0.0;
		lensLayer( p, 0.05, 0.003, 0.011, wet * 0.5, false, acc );
		lensLayer( p, 0.13, 0.01, 0.026, wet * 0.22, true, acc );

		if ( acc.cover > 0.001 ) {
			let n2 = acc.n2;
			let r2 = min( dot( n2, n2 ), 1.0 );
			let nz = sqrt( max( 1.0 - r2, 0.0 ) );
			// a drop is a strong fisheye lens: the image inside is inverted and blurred
			let off = n2 * -0.05 * ( 1.0 - nz * 0.5 );
			let inside = lensBlurred( uv + float2(off.x / aspect, off.y) );
			let edge = smoothstep( 0.45, 1.0, r2 );
			let highlight = smoothstep( 0.3, 0.0, length( n2 - float2(-0.3, -0.4) ) ) * 0.35;
			let dropCol = inside * lerp( 1.04, 0.7, edge ) + inside * highlight;
			col = lerp( col, dropCol, acc.cover );
		}

		// wet trails: slight blur and darkening
		col = lerp( col, lensBlurred( uv ) * 0.9, acc.trail * 0.6 );
	}
	return col;
}

[shader("fragment")] float4 fs(FSIn v):SV_Target0 { return float4(lensDroplets(v.uv),1.0); }
