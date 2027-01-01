// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/OceanFFT.js:467-532; entry points: main; stage: compute.
// OceanFFT; compute; entries: main; upstream label: Ocean FFT Columns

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
[[vk::binding(1, 1)]] RWStructuredBuffer<float4> tmp;
[[vk::binding(2, 1)]] RWStructuredBuffer<float> foam;
[[vk::binding(3, 1)]] RWStructuredBuffer<float4> mipSrc;
[[vk::binding(4, 1)]] [[vk::image_format("rgba16f")]] WTexture2DArray<float4> dispOut;
[[vk::binding(5, 1)]] [[vk::image_format("rgba16f")]] WTexture2DArray<float4> derivOut;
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
	let col = wid.x;
	let c = wid.y;
	let base = c * 65536u;

	for ( var e = 0u; e < 2u; e++ ) {
		let y = t + e * FFT_HALF;
		let idx = base + y * 256u + col;
		let r = fftBitReverse8( y ) * 2u;
		fftShared[ r ] = tmp[ idx * 2u ];
		fftShared[ r + 1u ] = tmp[ idx * 2u + 1u ];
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

	// DinurdoJK: a sailing map's wave tiles keep the choppiness physics uses; foam keeps Tidewater's.
	let sailingTile = ocean.sailing.x > 0.5 && c < 2u;
	let lambda = sailingTile ? ocean.sailing.z : ocean.choppiness;
	let foamLambda = ocean.choppiness;
	// DinurdoJK: the foam is stored on a grid the wind carries along by whole cells:
	// one slot per cell, so it moves without a second buffer or any resampling blur.
	let foamShift = uint2( ocean.sizes[ c ].yz );
	for ( var e = 0u; e < 2u; e++ ) {
		let y = t + e * FFT_HALF;
		let idx = base + y * 256u + col;
		let sign = twSelect( -1.0, 1.0, ( ( col + y ) & 1u ) == 0u );
		let A = fftShared[ y * 2u ] * sign;
		let B = fftShared[ y * 2u + 1u ] * sign;

		let Dx = A.x; let Dz = A.y; let Dy = A.z; let Dxz = A.w;
		let Dyx = B.x; let Dyz = B.y; let Dxx = B.z; let Dzz = B.w;

		let jxx = foamLambda * Dxx + 1.0;
		let jzz = foamLambda * Dzz + 1.0;
		let jxz = foamLambda * Dxz;
		let J = jxx * jzz - jxz * jxz;

		// Persistent foam: generated where the surface compresses (J < bias),
		// then slowly decays so whitecaps leave trailing foam patches.
		let foamSlot = base + ( ( y + 256u - foamShift.y ) & 255u ) * 256u + ( ( col + 256u - foamShift.x ) & 255u );
		let prev = foam[ foamSlot ];
		let gen = sat( ( ocean.foamBias - J ) * ocean.foamGain );
		let f = prev * exp( - ocean.foamDecay * frame.dt ) + gen * ocean.foamAdd * frame.dt;
		let fNew = clamp( max( f, gen * 0.5 ), 0.0, 1.5 );
		foam[ foamSlot ] = fNew;

		let uv = uint2( col, y );
		let vDisp = float4( lambda * Dx, Dy, lambda * Dz, fNew );
		let vDeriv = float4( Dyx, Dyz, lambda * Dxx, lambda * Dzz );
		dispOut.Store( int3(int2(uv), int(c)), vDisp );
		derivOut.Store( int3(int2(uv), int(c)), vDeriv );
		mipSrc[ idx * 2u ] = vDisp;
		mipSrc[ idx * 2u + 1u ] = vDeriv;
	}
}
