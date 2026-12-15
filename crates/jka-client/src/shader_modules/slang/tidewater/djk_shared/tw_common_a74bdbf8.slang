#ifndef TW_SHARED_A74BDBF84282
#define TW_SHARED_A74BDBF84282
// ---- common

static const float PI = 3.141592653589793;
static const float TWO_PI = 6.283185307179586;
static const float INV_PI = 0.3183098861837907;
static const float EPS = 1e-5;

float sat( float x ) { return clamp( x, 0.0, 1.0 ); }
float3 sat3( float3 x ) { return clamp( x, (float3)(0.0), (float3)(1.0) ); }
float pow2( float x ) { return x * x; }
float pow4( float x ) { let y = x * x; return y * y; }
float pow5( float x ) { let y = x * x; return y * y * x; }
float luminance( float3 c ) { return dot( c, float3( 0.2126, 0.7152, 0.0722 ) ); }
float remap( float x, float a, float b, float c, float d ) { return c + ( x - a ) * ( d - c ) / ( b - a ); }
float remapClamp( float x, float a, float b, float c, float d ) { return lerp( c, d, sat( ( x - a ) / ( b - a ) ) ); }
float2 rotate2( float2 v, float a ) { let c = cos( a ); let s = sin( a ); return float2( c * v.x - s * v.y, s * v.x + c * v.y ); }
#endif
