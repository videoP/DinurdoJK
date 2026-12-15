#ifndef TW_SHARED_5E5C27B35E41
#define TW_SHARED_5E5C27B35E41
// ---- hashes

uint pcg( uint v ) {
	let state = v * 747796405u + 2891336453u;
	let word = ( ( state >> ( ( state >> 28u ) + 4u ) ) ^ state ) * 277803737u;
	return ( word >> 22u ) ^ word;
}
uint3 pcg3( uint3 v0 ) {
	var v = v0 * 1664525u + 1013904223u;
	v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
	v ^= v >> (uint3)(16u);
	v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
	return v;
}
float u32ToUnit( uint h ) { return float( h >> 8u ) * ( 1.0 / 16777216.0 ) + ( 0.5 / 16777216.0 ); }
// float hash in [0, 1) of a float seed (TSL hash())
float hash11( float p ) { return u32ToUnit( pcg( asuint( p ) ^ 0x9e3779b9u ) ); }
float hash21( float2 p ) { return u32ToUnit( pcg( asuint( p.x ) ^ pcg( asuint( p.y ) ) ) ); }
float hash31( float3 p ) { return u32ToUnit( pcg3( asuint( p ) ).x ); }
float2 hash22( float2 p ) {
	let h = pcg3( uint3( asuint( p ), 0x51ed270bu ) );
	return float2( u32ToUnit( h.x ), u32ToUnit( h.y ) );
}
float3 hash33( float3 p ) {
	let h = pcg3( asuint( p ) );
	return float3( u32ToUnit( h.x ), u32ToUnit( h.y ), u32ToUnit( h.z ) );
}
float hashU( uint a, uint b ) { return u32ToUnit( pcg( a ^ pcg( b ) ) ); }
uint3 ihash3( int3 p ) { return pcg3( asuint( p ) ); }

// Jimenez interleaved gradient noise at a pixel (0..1)
float interleavedGradientNoise( float2 px ) { return frac( 52.9829189 * frac( dot( px, float2( 0.06711056, 0.00583715 ) ) ) ); }

// i-th of n points of a Vogel disc (unit radius), rotated by phi
float2 vogelDiskSample( int i, int n, float phi ) {
	let r = sqrt( ( float( i ) + 0.5 ) / float( n ) );
	let theta = float( i ) * 2.399963229728653 + phi;
	return float2( cos( theta ), sin( theta ) ) * r;
}
#endif
