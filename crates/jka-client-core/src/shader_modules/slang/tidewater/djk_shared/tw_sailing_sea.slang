#ifndef DJK_SAILING_SEA
#define DJK_SAILING_SEA
// The sea of a jaPRO sailing map: what BG_SailingSea's SS_Sample (bg_sailing.c) floats boats in.
// Cascades 0 and 1 hold its two wave tiles, each read as three shifted copies blended on a
// triangle grid (SS_Scatter); one analytic swell joins cascade 0. Cascades 2 and 3 stay
// Tidewater's own short waves, which are only drawn. Change it together with bg_sailing.c.
// Needs `ocean` and `smpLinearRepeat`. TW_SAILING 0 compiles it out.
#ifndef TW_SAILING
#define TW_SAILING 1
#endif

bool oceanSailing() {
#if TW_SAILING
	return ocean.sailing.x > 0.5;
#else
	return false;
#endif
}

// Whitecaps keep Tidewater's own choppiness: the scale from the drawn strain to its strain.
float oceanFoamStrain() {
	return oceanSailing() ? min(ocean.choppiness / max(ocean.sailing.z, 0.01), 1.0) : 1.0;
}

struct SailingScatter { float2 offset[3]; float3 weight; };

uint sailingNoiseBits( int x, int y, uint seed ) {
	let h0 = ( uint( x ) * 0x27d4eb2du ) ^ ( uint( y ) * 0x165667b1u ) ^ seed;
	let h1 = ( h0 ^ ( h0 >> 15u ) ) * 0x85ebca6bu;
	let h2 = ( h1 ^ ( h1 >> 13u ) ) * 0xc2b2ae35u;
	return h2 ^ ( h2 >> 16u );
}

SailingScatter sailingScatter( float2 xz, float tile, int cascade ) {
	let p = float2( xz.x * 0.8 - xz.y * 0.6, xz.x * 0.6 + xz.y * 0.8 ) / ( tile * 0.93 );
	let skewed = float2( p.x - p.y * 0.57735027, p.y * 1.15470054 );
	let cell = floor( skewed );
	let f = skewed - cell;
	let w = 1.0 - f.x - f.y;
	float3 bary; float2 corner[3];
	if ( w > 0.0 ) {
		bary = float3( w, f.y, f.x );
		corner[0] = cell; corner[1] = cell + float2( 0.0, 1.0 ); corner[2] = cell + float2( 1.0, 0.0 );
	} else {
		bary = float3( -w, 1.0 - f.y, 1.0 - f.x );
		corner[0] = cell + 1.0; corner[1] = cell + float2( 1.0, 0.0 ); corner[2] = cell + float2( 0.0, 1.0 );
	}
	var raised = bary * bary * bary;
	let least = max( raised.x, max( raised.y, raised.z ) ) * 0.02;
	raised = float3( raised.x < least ? 0.0 : raised.x, raised.y < least ? 0.0 : raised.y, raised.z < least ? 0.0 : raised.z );
	SailingScatter o;
	o.weight = raised / max( length( raised ), 1e-20 );
	let seed = ( 211u + uint( cascade ) ) * 0x9e3779b9u;
	for ( int i = 0; i < 3; i++ ) {
		let v = int2( corner[i] );
		o.offset[i] = float2( float( sailingNoiseBits( v.x, v.y, seed ) ), float( sailingNoiseBits( v.x, v.y, seed ^ 0x5bd1e995u ) ) )
			* ( 1.0 / 4294967296.0 ) * tile;
	}
	return o;
}

// The swell's displacement (x, height, z) of grid point xz; gone where `spacing` (m) cannot carry it.
float3 sailingSwellDisplacement( float2 xz, float spacing ) {
	let s = ocean.sailingSwell;
	let a = s.z * ( 1.0 - smoothstep( 0.25, 0.5, spacing * s.w / 6.28318531 ) );
	let phase = dot( xz, s.xy ) * s.w - ocean.sailing.w;
	let along = a * ocean.sailingSwell2.x * cos( phase );
	return float3( s.x * along, a * sin( phase ), s.y * along );
}

// dh/dx, dh/dz, dDx/dx, dDz/dz of the swell, as oceanDerivatives stores them.
float4 sailingSwellDerivatives( float2 xz, float spacing ) {
	let s = ocean.sailingSwell;
	let a = s.z * s.w * ( 1.0 - smoothstep( 0.25, 0.5, spacing * s.w / 6.28318531 ) );
	let phase = dot( xz, s.xy ) * s.w - ocean.sailing.w;
	return float4( s.xy * ( a * cos( phase ) ), s.xy * s.xy * ( -a * ocean.sailingSwell2.x * sin( phase ) ) );
}

float sailingSpacing( int c, float level ) { return ocean.sizes[ c ].x / 256.0 * exp2( level ); }

// Cascade c of `field` (oceanDisplacement) at xz: displacement, foam in w.
float4 oceanDisplacementAt( Texture2DArray<float4> field, float2 xz, int c, float level ) {
	if ( oceanSailing() && c < 2 ) {
		let tile = ocean.sizes[ c ].x;
		let at = sailingScatter( xz, tile, c );
		var sum = (float4)(0.0);
		for ( int i = 0; i < 3; i++ ) {
			if ( at.weight[i] > 0.0 ) {
				sum += field.SampleLevel( smpLinearRepeat, float3( ( xz + at.offset[i] ) / tile, float( c ) ), level ) * at.weight[i];
			}
		}
		sum *= ocean.sailing.y;
		if ( c == 0 ) { sum.xyz += sailingSwellDisplacement( xz, sailingSpacing( 0, level ) ); }
		return sum;
	}
	return field.SampleLevel( smpLinearRepeat, float3( xz / ocean.sizes[ c ].x, float( c ) ), level );
}

// Cascade c of `field` (oceanDerivatives) at xz: slopes in xy, dDx/dx and dDz/dz in zw.
float4 oceanDerivativesAt( Texture2DArray<float4> field, float2 xz, int c, float level ) {
	if ( oceanSailing() && c < 2 ) {
		let tile = ocean.sizes[ c ].x;
		let at = sailingScatter( xz, tile, c );
		var sum = (float4)(0.0);
		for ( int i = 0; i < 3; i++ ) {
			if ( at.weight[i] > 0.0 ) {
				sum += field.SampleLevel( smpLinearRepeat, float3( ( xz + at.offset[i] ) / tile, float( c ) ), level ) * at.weight[i];
			}
		}
		sum *= ocean.sailing.y;
		if ( c == 0 ) { sum += sailingSwellDerivatives( xz, sailingSpacing( 0, level ) ); }
		return sum;
	}
	return field.SampleLevel( smpLinearRepeat, float3( xz / ocean.sizes[ c ].x, float( c ) ), level );
}

// The same for a pixel, filtered over its footprint (dx, dz: xz's screen derivatives). A sailing
// map's tiles only: the copies' offsets jump, so the footprint cannot come from the lookup.
float4 sailingDerivativesGrad( Texture2DArray<float4> field, SamplerState filtered, float2 xz, int c, float2 dx, float2 dz ) {
	let tile = ocean.sizes[ c ].x;
	let at = sailingScatter( xz, tile, c );
	var sum = (float4)(0.0);
	for ( int i = 0; i < 3; i++ ) {
		if ( at.weight[i] > 0.0 ) {
			sum += field.SampleGrad( filtered, float3( ( xz + at.offset[i] ) / tile, float( c ) ), dx / tile, dz / tile ) * at.weight[i];
		}
	}
	sum *= ocean.sailing.y;
	if ( c == 0 ) { sum += sailingSwellDerivatives( xz, max( length( dx ), length( dz ) ) ); }
	return sum;
}
#endif
