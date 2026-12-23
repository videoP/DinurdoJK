#ifndef TW_SHARED_B25E4C8C4EEE
#define TW_SHARED_B25E4C8C4EEE
// ---- fftHelpers
static const uint FFT_N = 256u;
static const uint FFT_HALF = 128u;
static const float FFT_G = 9.81;

uint fftBitReverse8( uint v ) {
	var r = v;
	r = ( ( r & 0x55u ) << 1u ) | ( ( r >> 1u ) & 0x55u );
	r = ( ( r & 0x33u ) << 2u ) | ( ( r >> 2u ) & 0x33u );
	r = ( ( r & 0x0Fu ) << 4u ) | ( ( r >> 4u ) & 0x0Fu );
	return r;
}

// complex multiply of two packed complex numbers (v.xy, v.zw) by scalar complex w
float4 fftCmul2( float4 v, float2 w ) {
	return float4( v.x * w.x - v.y * w.y, v.x * w.y + v.y * w.x, v.z * w.x - v.w * w.y, v.z * w.y + v.w * w.x );
}

// PCG hash
uint fftPcg( uint v ) {
	let state = v * 747796405u + 2891336453u;
	let word = ( ( state >> ( ( state >> 28u ) + 4u ) ) ^ state ) * 277803737u;
	return ( word >> 22u ) ^ word;
}
float fftToUnit( uint h ) { return float( h >> 8u ) * ( 1.0 / 16777216.0 ) + ( 0.5 / 16777216.0 ); }
groupshared float4 fftShared[512];
#endif
