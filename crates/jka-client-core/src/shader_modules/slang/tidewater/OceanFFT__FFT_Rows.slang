// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/OceanFFT.js:408-465; entry points: main; stage: compute.
// OceanFFT; compute; entries: main; upstream label: Ocean FFT Rows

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
[[vk::binding(3, 1)]] RWStructuredBuffer<float4> tmp;
#include "djk_shared/tw_common_a74bdbf8.slang"

#include "djk_shared/tw_depth_ca6467fa.slang"

#include "djk_shared/tw_hashes_5e5c27b3.slang"

#include "djk_shared/tw_noise_89625dda.slang"

#include "djk_shared/tw_normals_2a135b94.slang"

#include "djk_shared/tw_color_bd4a2737.slang"

#include "djk_shared/tw_fft_helpers_b25e4c8c.slang"

[shader("compute")]
[numthreads(128, 1, 1)]
void main( uint3 lid : SV_GroupThreadID, uint3 wid : SV_GroupID ) {
	let t = lid.x;
	let row = wid.x;
	let c = wid.y;
	let base = c * 65536u + row * 256u;
	let time = ocean.time;

	for ( var e = 0u; e < 2u; e++ ) {
		let x = t + e * FFT_HALF;
		let idx = base + x;
		let w = waveData[ idx ];
		let hv = h0[ idx ];
		let ph = w.w * time;
		let cs = cos( ph ); let sn = sin( ph );

		// h = h0 * e^{i w t} + conj(h0(-k)) * e^{-i w t}
		let hr = hv.x * cs - hv.y * sn + hv.z * cs + hv.w * sn;
		let hi = hv.x * sn + hv.y * cs - hv.z * sn + hv.w * cs;

		let kx = w.x; let kz = w.y; let ik = w.z;
		let fx = kx * ik; let fz = kz * ik;

		// Dx_hat = i kx/k h, Dz_hat = i kz/k h  ->  c0 = Dx + i Dz
		let c0 = float2( - ( fx * hi + fz * hr ), fx * hr - fz * hi );
		// c1 = Dy + i dDx/dz,  dDx/dz_hat = -kx kz / k h
		let q = - ( kx * kz * ik );
		let c1 = float2( hr - q * hi, hi + q * hr );
		// c2 = dDy/dx + i dDy/dz
		let c2 = float2( - ( kx * hi + kz * hr ), kx * hr - kz * hi );
		// c3 = dDx/dx + i dDz/dz
		let a = - ( kx * kx * ik ); let b = - ( kz * kz * ik );
		let c3 = float2( a * hr - b * hi, a * hi + b * hr );

		let r = fftBitReverse8( x ) * 2u;
		fftShared[ r ] = float4( c0, c1 );
		fftShared[ r + 1u ] = float4( c2, c3 );
	}

	GroupMemoryBarrierWithGroupSync();

	{
		let pos = t & 0u;
		let i = ( ( t >> 0u ) << 1u ) | pos;
		let j = i + 1u;
		let ang = float( pos ) * 3.141592653590;
		let w = float2( cos( ang ), sin( ang ) );
		let i2 = i * 2u; let j2 = j * 2u;
		let a0 = fftShared[ i2 ]; let a1 = fftShared[ i2 + 1u ];
		let b0 = fftCmul2( fftShared[ j2 ], w ); let b1 = fftCmul2( fftShared[ j2 + 1u ], w );
		fftShared[ i2 ] = a0 + b0;
		fftShared[ i2 + 1u ] = a1 + b1;
		fftShared[ j2 ] = a0 - b0;
		fftShared[ j2 + 1u ] = a1 - b1;
		GroupMemoryBarrierWithGroupSync();
	}
	{
		let pos = t & 1u;
		let i = ( ( t >> 1u ) << 2u ) | pos;
		let j = i + 2u;
		let ang = float( pos ) * 1.570796326795;
		let w = float2( cos( ang ), sin( ang ) );
		let i2 = i * 2u; let j2 = j * 2u;
		let a0 = fftShared[ i2 ]; let a1 = fftShared[ i2 + 1u ];
		let b0 = fftCmul2( fftShared[ j2 ], w ); let b1 = fftCmul2( fftShared[ j2 + 1u ], w );
		fftShared[ i2 ] = a0 + b0;
		fftShared[ i2 + 1u ] = a1 + b1;
		fftShared[ j2 ] = a0 - b0;
		fftShared[ j2 + 1u ] = a1 - b1;
		GroupMemoryBarrierWithGroupSync();
	}
	{
		let pos = t & 3u;
		let i = ( ( t >> 2u ) << 3u ) | pos;
		let j = i + 4u;
		let ang = float( pos ) * 0.785398163397;
		let w = float2( cos( ang ), sin( ang ) );
		let i2 = i * 2u; let j2 = j * 2u;
		let a0 = fftShared[ i2 ]; let a1 = fftShared[ i2 + 1u ];
		let b0 = fftCmul2( fftShared[ j2 ], w ); let b1 = fftCmul2( fftShared[ j2 + 1u ], w );
		fftShared[ i2 ] = a0 + b0;
		fftShared[ i2 + 1u ] = a1 + b1;
		fftShared[ j2 ] = a0 - b0;
		fftShared[ j2 + 1u ] = a1 - b1;
		GroupMemoryBarrierWithGroupSync();
	}
	{
		let pos = t & 7u;
		let i = ( ( t >> 3u ) << 4u ) | pos;
		let j = i + 8u;
		let ang = float( pos ) * 0.392699081699;
		let w = float2( cos( ang ), sin( ang ) );
		let i2 = i * 2u; let j2 = j * 2u;
		let a0 = fftShared[ i2 ]; let a1 = fftShared[ i2 + 1u ];
		let b0 = fftCmul2( fftShared[ j2 ], w ); let b1 = fftCmul2( fftShared[ j2 + 1u ], w );
		fftShared[ i2 ] = a0 + b0;
		fftShared[ i2 + 1u ] = a1 + b1;
		fftShared[ j2 ] = a0 - b0;
		fftShared[ j2 + 1u ] = a1 - b1;
		GroupMemoryBarrierWithGroupSync();
	}
	{
		let pos = t & 15u;
		let i = ( ( t >> 4u ) << 5u ) | pos;
		let j = i + 16u;
		let ang = float( pos ) * 0.196349540849;
		let w = float2( cos( ang ), sin( ang ) );
		let i2 = i * 2u; let j2 = j * 2u;
		let a0 = fftShared[ i2 ]; let a1 = fftShared[ i2 + 1u ];
		let b0 = fftCmul2( fftShared[ j2 ], w ); let b1 = fftCmul2( fftShared[ j2 + 1u ], w );
		fftShared[ i2 ] = a0 + b0;
		fftShared[ i2 + 1u ] = a1 + b1;
		fftShared[ j2 ] = a0 - b0;
		fftShared[ j2 + 1u ] = a1 - b1;
		GroupMemoryBarrierWithGroupSync();
	}
	{
		let pos = t & 31u;
		let i = ( ( t >> 5u ) << 6u ) | pos;
		let j = i + 32u;
		let ang = float( pos ) * 0.098174770425;
		let w = float2( cos( ang ), sin( ang ) );
		let i2 = i * 2u; let j2 = j * 2u;
		let a0 = fftShared[ i2 ]; let a1 = fftShared[ i2 + 1u ];
		let b0 = fftCmul2( fftShared[ j2 ], w ); let b1 = fftCmul2( fftShared[ j2 + 1u ], w );
		fftShared[ i2 ] = a0 + b0;
		fftShared[ i2 + 1u ] = a1 + b1;
		fftShared[ j2 ] = a0 - b0;
		fftShared[ j2 + 1u ] = a1 - b1;
		GroupMemoryBarrierWithGroupSync();
	}
	{
		let pos = t & 63u;
		let i = ( ( t >> 6u ) << 7u ) | pos;
		let j = i + 64u;
		let ang = float( pos ) * 0.049087385212;
		let w = float2( cos( ang ), sin( ang ) );
		let i2 = i * 2u; let j2 = j * 2u;
		let a0 = fftShared[ i2 ]; let a1 = fftShared[ i2 + 1u ];
		let b0 = fftCmul2( fftShared[ j2 ], w ); let b1 = fftCmul2( fftShared[ j2 + 1u ], w );
		fftShared[ i2 ] = a0 + b0;
		fftShared[ i2 + 1u ] = a1 + b1;
		fftShared[ j2 ] = a0 - b0;
		fftShared[ j2 + 1u ] = a1 - b1;
		GroupMemoryBarrierWithGroupSync();
	}
	{
		let pos = t & 127u;
		let i = ( ( t >> 7u ) << 8u ) | pos;
		let j = i + 128u;
		let ang = float( pos ) * 0.024543692606;
		let w = float2( cos( ang ), sin( ang ) );
		let i2 = i * 2u; let j2 = j * 2u;
		let a0 = fftShared[ i2 ]; let a1 = fftShared[ i2 + 1u ];
		let b0 = fftCmul2( fftShared[ j2 ], w ); let b1 = fftCmul2( fftShared[ j2 + 1u ], w );
		fftShared[ i2 ] = a0 + b0;
		fftShared[ i2 + 1u ] = a1 + b1;
		fftShared[ j2 ] = a0 - b0;
		fftShared[ j2 + 1u ] = a1 - b1;
		GroupMemoryBarrierWithGroupSync();
	}

	for ( var e = 0u; e < 2u; e++ ) {
		let x = t + e * FFT_HALF;
		let o = ( base + x ) * 2u;
		tmp[ o ] = fftShared[ x * 2u ];
		tmp[ o + 1u ] = fftShared[ x * 2u + 1u ];
	}
}
