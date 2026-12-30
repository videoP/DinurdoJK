// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/OceanFFT.js:297-347; entry points: main; stage: compute.
// OceanFFT; compute; entries: main; upstream label: Ocean Init Spectrum

#include "djk_shared/tw_frame.slang"


#include "djk_shared/tw_ocean_params.slang"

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
[[vk::binding(0, 1)]] ConstantBuffer<OceanParams> ocean;
[[vk::binding(1, 1)]] RWStructuredBuffer<float4> h0;
[[vk::binding(2, 1)]] RWStructuredBuffer<float4> waveData;
#include "djk_shared/tw_common_a74bdbf8.slang"

#include "djk_shared/tw_depth_ca6467fa.slang"

#include "djk_shared/tw_hashes_5e5c27b3.slang"

#include "djk_shared/tw_noise_89625dda.slang"

#include "djk_shared/tw_normals_2a135b94.slang"

#include "djk_shared/tw_color_bd4a2737.slang"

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

float dispersion( float k ) { return sqrt( k * FFT_G * tanh( min( k * ocean.depth, 20.0 ) ) ); }

float dispersionDerivative( float k ) {
	let kd = min( k * ocean.depth, 20.0 );
	let th = tanh( kd );
	let ch = cosh( kd );
	return FFT_G * ( ocean.depth * k / ( ch * ch ) + th ) / dispersion( k ) * 0.5;
}

float tmaCorrection( float omega ) {
	let omegaH = omega * sqrt( ocean.depth / FFT_G );
	let a = omegaH * omegaH * 0.5;
	let b = 1.0 - pow( 2.0 - omegaH, 2.0 ) * 0.5;
	return twSelect( twSelect( 1.0, b, omegaH < 2.0 ), a, omegaH <= 1.0 );
}

float jonswap( float omega, float4 sysA, float4 sysB ) {
	let alpha = sysB.x; let peakOmega = sysB.y; let gamma = sysB.z;
	let sigma = twSelect( 0.09, 0.07, omega <= peakOmega );
	let d = omega - peakOmega;
	let r = exp( - d * d / ( sigma * sigma * peakOmega * peakOmega * 2.0 ) );
	let inv = 1.0 / omega;
	let po = peakOmega * inv;
	return sysA.x * tmaCorrection( omega ) * alpha * ( FFT_G * FFT_G )
		* pow( inv, 5.0 )
		* exp( pow( po, 4.0 ) * -1.25 )
		* pow( abs( gamma ), r );
}

float normalisationFactor( float s ) {
	let s2 = s * s; let s3 = s2 * s; let s4 = s3 * s;
	let lo = s4 * -0.000564 + s3 * 0.00776 - s2 * 0.044 + s * 0.192 + 0.163;
	let hi = s4 * -4.80e-08 + s3 * 1.07e-05 - s2 * 9.53e-04 + s * 5.90e-02 + 3.93e-01;
	return twSelect( hi, lo, s < 5.0 );
}

float directionSpectrum( float theta, float omega, float4 sysA, float4 sysB ) {
	let peakOmega = sysB.y;
	let ratio = omega / peakOmega;
	let spreadPower = twSelect( pow( abs( ratio ), 5.0 ) * 6.97, pow( abs( ratio ), -2.5 ) * 9.77, omega > peakOmega );
	let s = spreadPower + tanh( min( ratio, 20.0 ) ) * 16.0 * sysA.w * sysA.w;
	let dTheta = theta - sysA.y;
	let cos2s = normalisationFactor( s ) * pow( abs( cos( dTheta * 0.5 ) ), s * 2.0 );
	let cosT = cos( dTheta );
	let base = cosT * cosT * ( 2.0 / PI ) * twSelect( 0.0, 1.0, cosT > 0.0 );
	return lerp( base, cos2s, sysA.z );
}

float shortWavesFade( float k, float4 sysB ) { return exp( - sysB.w * sysB.w * k * k ); }

[shader("compute")]
[numthreads(16, 16, 1)]
void main( uint3 gid : SV_DispatchThreadID ) {
	let x = int( gid.x ); let y = int( gid.y ); let c = int( gid.z );
	let idx = c * 65536 + y * 256 + x;

	let L = ocean.sizes[ c ].x;
	let dk = TWO_PI / L;
	let kx = float( x - 128 ) * dk;
	let kz = float( y - 128 ) * dk;
	let kLen = length( float2( kx, kz ) );

	var outH = (float4)(0.0);
	var outW = float4( kx, kz, 0.0, 0.0 );

	if ( kLen >= ocean.cuts[ c ].x && kLen <= ocean.cuts[ c ].y ) {
		var omega = dispersion( kLen );
		// DinurdoJK: a sailing map's clock wraps every 4096 s (SAILING_SEA_FOLD_PERIOD): whole turns only.
		if ( ocean.sailing.x > 0.5 ) { omega = max( round( omega * ( 4096.0 / TWO_PI ) ), 1.0 ) * ( TWO_PI / 4096.0 ); }
		let dOmega = dispersionDerivative( kLen );
		let theta = atan2( kz, kx );

		let sa0 = ocean.sysA[ 0 ]; let sb0 = ocean.sysB[ 0 ];
		let sa1 = ocean.sysA[ 1 ]; let sb1 = ocean.sysB[ 1 ];

		let S0 = jonswap( omega, sa0, sb0 ) * directionSpectrum( theta, omega, sa0, sb0 ) * shortWavesFade( kLen, sb0 );
		let S1 = jonswap( omega, sa1, sb1 ) * directionSpectrum( theta, omega, sa1, sb1 ) * shortWavesFade( kLen, sb1 );
		let S = max( S0 + S1, 0.0 );

		// E|h0|^2 = S(k) dk^2 / 2 so that var(height) = sum S(k) dk^2 (h has both +k and -k terms)
		let amp = sqrt( S * abs( dOmega ) / kLen * dk * dk ) * 0.5;

		// gaussian random pair (Box-Muller)
		let seed = uint( idx ) * 4u + ocean.seed * 7919u;
		let u1 = fftToUnit( fftPcg( seed ) );
		let u2 = fftToUnit( fftPcg( seed + 1u ) );
		let r = sqrt( log( u1 ) * -2.0 );
		let g0 = r * cos( u2 * TWO_PI );
		let g1 = r * sin( u2 * TWO_PI );

		outH = float4( g0 * amp, g1 * amp, 0.0, 0.0 );
		outW = float4( kx, kz, 1.0 / kLen, omega );
	}

	h0[ idx ] = outH;
	waveData[ idx ] = outW;
}
