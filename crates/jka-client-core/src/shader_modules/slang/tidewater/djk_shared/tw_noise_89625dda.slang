#ifndef TW_SHARED_89625DDA88DA
#define TW_SHARED_89625DDA88DA
// ---- gradient noise: MaterialX (three's MaterialXNoise.js) bit for bit — the same Jenkins
// lookup3 hash, gradients, quintic fade and gradient scales (0.6616 in 2D, 0.982 in 3D), so the
// procedural patterns land where they did in the three.js version.

uint _mxRotl( uint x, uint k ) { return ( x << k ) | ( x >> ( 32u - k ) ); }
uint _mxFinal( uint a0, uint b0, uint c0 ) {
	var a = a0; var b = b0; var c = c0;
	c ^= b; c -= _mxRotl( b, 14u );
	a ^= c; a -= _mxRotl( c, 11u );
	b ^= a; b -= _mxRotl( a, 25u );
	c ^= b; c -= _mxRotl( b, 16u );
	a ^= c; a -= _mxRotl( c, 4u );
	b ^= a; b -= _mxRotl( a, 14u );
	c ^= b; c -= _mxRotl( b, 24u );
	return c;
}
uint mxHash2( int x, int y ) { let s = 0xdeadbeefu + ( 2u << 2u ) + 13u; return _mxFinal( s + uint( x ), s + uint( y ), s ); }
uint mxHash3( int x, int y, int z ) { let s = 0xdeadbeefu + ( 3u << 2u ) + 13u; return _mxFinal( s + uint( x ), s + uint( y ), s + uint( z ) ); }
float _mxGrad2( uint hash, float x, float y ) {
	let h = hash & 7u;
	let u = twSelect( y, x, h < 4u );
	let v = 2.0 * twSelect( x, y, h < 4u );
	return twSelect( u, - u, ( h & 1u ) != 0u ) + twSelect( v, - v, ( h & 2u ) != 0u );
}
float _gradDot3( uint h, float3 p ) {
	let hh = h & 15u;
	let u = twSelect( p.y, p.x, hh < 8u );
	let v = twSelect( twSelect( p.z, p.x, hh == 12u || hh == 14u ), p.y, hh < 4u );
	return twSelect( u, - u, ( hh & 1u ) != 0u ) + twSelect( v, - v, ( hh & 2u ) != 0u );
}
float3 _fade3( float3 t ) { return t * t * t * ( t * ( t * 6.0 - 15.0 ) + 10.0 ); }
uint _h3( int3 i ) { return mxHash3( i.x, i.y, i.z ); }

float perlin3( float3 p ) {
	let fl = floor( p );
	let i = (int3)(fl);
	let f = p - fl;
	let u = _fade3( f );
	let n000 = _gradDot3( _h3( i ), f );
	let n100 = _gradDot3( _h3( i + int3( 1, 0, 0 ) ), f - float3( 1.0, 0.0, 0.0 ) );
	let n010 = _gradDot3( _h3( i + int3( 0, 1, 0 ) ), f - float3( 0.0, 1.0, 0.0 ) );
	let n110 = _gradDot3( _h3( i + int3( 1, 1, 0 ) ), f - float3( 1.0, 1.0, 0.0 ) );
	let n001 = _gradDot3( _h3( i + int3( 0, 0, 1 ) ), f - float3( 0.0, 0.0, 1.0 ) );
	let n101 = _gradDot3( _h3( i + int3( 1, 0, 1 ) ), f - float3( 1.0, 0.0, 1.0 ) );
	let n011 = _gradDot3( _h3( i + int3( 0, 1, 1 ) ), f - float3( 0.0, 1.0, 1.0 ) );
	let n111 = _gradDot3( _h3( i + int3( 1, 1, 1 ) ), f - float3( 1.0, 1.0, 1.0 ) );
	let x0 = lerp( lerp( n000, n100, u.x ), lerp( n010, n110, u.x ), u.y );
	let x1 = lerp( lerp( n001, n101, u.x ), lerp( n011, n111, u.x ), u.y );
	return lerp( x0, x1, u.z ) * 0.982;
}
float perlin2( float2 p ) {
	let fl = floor( p );
	let X = int( fl.x ); let Y = int( fl.y );
	let fx = p.x - fl.x; let fy = p.y - fl.y;
	let u = _fade3( float3( fx, fy, 0.0 ) );
	let v0 = _mxGrad2( mxHash2( X, Y ), fx, fy );
	let v1 = _mxGrad2( mxHash2( X + 1, Y ), fx - 1.0, fy );
	let v2 = _mxGrad2( mxHash2( X, Y + 1 ), fx, fy - 1.0 );
	let v3 = _mxGrad2( mxHash2( X + 1, Y + 1 ), fx - 1.0, fy - 1.0 );
	let s1 = 1.0 - u.x;
	return ( ( 1.0 - u.y ) * ( v0 * s1 + v1 * u.x ) + u.y * ( v2 * s1 + v3 * u.x ) ) * 0.6616;
}
float mx_noise_float3( float3 p ) { return perlin3( p ); }
float mx_noise_float2( float2 p ) { return perlin2( p ); }
// MaterialX vec3 noise: one hash per corner, its three low bytes pick the gradients
float3 _mxGrad3v( uint h, float3 p ) { return float3( _gradDot3( h & 0xffu, p ), _gradDot3( ( h >> 8u ) & 0xffu, p ), _gradDot3( ( h >> 16u ) & 0xffu, p ) ); }
float3 mx_noise_vec3( float3 p ) {
	let fl = floor( p );
	let i = (int3)(fl);
	let f = p - fl;
	let u = _fade3( f );
	let n000 = _mxGrad3v( _h3( i ), f );
	let n100 = _mxGrad3v( _h3( i + int3( 1, 0, 0 ) ), f - float3( 1.0, 0.0, 0.0 ) );
	let n010 = _mxGrad3v( _h3( i + int3( 0, 1, 0 ) ), f - float3( 0.0, 1.0, 0.0 ) );
	let n110 = _mxGrad3v( _h3( i + int3( 1, 1, 0 ) ), f - float3( 1.0, 1.0, 0.0 ) );
	let n001 = _mxGrad3v( _h3( i + int3( 0, 0, 1 ) ), f - float3( 0.0, 0.0, 1.0 ) );
	let n101 = _mxGrad3v( _h3( i + int3( 1, 0, 1 ) ), f - float3( 1.0, 0.0, 1.0 ) );
	let n011 = _mxGrad3v( _h3( i + int3( 0, 1, 1 ) ), f - float3( 0.0, 1.0, 1.0 ) );
	let n111 = _mxGrad3v( _h3( i + int3( 1, 1, 1 ) ), f - float3( 1.0, 1.0, 1.0 ) );
	let x0 = lerp( lerp( n000, n100, u.x ), lerp( n010, n110, u.x ), u.y );
	let x1 = lerp( lerp( n001, n101, u.x ), lerp( n011, n111, u.x ), u.y );
	return lerp( x0, x1, u.z ) * 0.982;
}
float mx_fractal_noise_float3( float3 p, int octaves, float lacunarity, float diminish ) {
	var r = 0.0; var amp = 1.0; var q = p;
	for ( var i = 0; i < octaves; i++ ) { r += amp * perlin3( q ); amp *= diminish; q *= lacunarity; }
	return r;
}
float mx_cell_noise_float3( float3 p ) { let i = (int3)(floor( p )); return float( mxHash3( i.x, i.y, i.z ) ) / float( 0xffffffffu ); }
float mx_cell_noise_float2( float2 p ) { let i = (int2)(floor( p )); return float( mxHash2( i.x, i.y ) ) / float( 0xffffffffu ); }
// distances to the nearest two feature points (F1, F2), jitter 0..1
float2 mx_worley_noise_vec2_3( float3 p, float jitter ) {
	let i = (int3)(floor( p ));
	let f = frac( p );
	var d1 = 1e9; var d2 = 1e9;
	for ( var z = -1; z <= 1; z++ ) { for ( var y = -1; y <= 1; y++ ) { for ( var x = -1; x <= 1; x++ ) {
		let c = int3( x, y, z );
		let h = ihash3( i + c );
		let o = float3( float( c.x ), float( c.y ), float( c.z ) ) + ( float3( u32ToUnit( h.x ), u32ToUnit( h.y ), u32ToUnit( h.z ) ) - 0.5 ) * jitter + 0.5 - f;
		let d = dot( o, o );
		if ( d < d1 ) { d2 = d1; d1 = d; } else if ( d < d2 ) { d2 = d; }
	} } }
	return sqrt( float2( d1, d2 ) );
}
float2 mx_worley_noise_vec2_2( float2 p, float jitter ) {
	let i = (int2)(floor( p ));
	let f = frac( p );
	var d1 = 1e9; var d2 = 1e9;
	for ( var y = -1; y <= 1; y++ ) { for ( var x = -1; x <= 1; x++ ) {
		let c = int2( x, y );
		let h = ihash3( int3( i + c, 0 ) );
		let o = float2( float( c.x ), float( c.y ) ) + ( float2( u32ToUnit( h.x ), u32ToUnit( h.y ) ) - 0.5 ) * jitter + 0.5 - f;
		let d = dot( o, o );
		if ( d < d1 ) { d2 = d1; d1 = d; } else if ( d < d2 ) { d2 = d; }
	} }
	return sqrt( float2( d1, d2 ) );
}
#endif
