// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/ComputeMips.js:78-97; entry points: main; stage: compute.
// Caustics; compute; entries: main; upstream label: causticsFine mips B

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
[[vk::binding(0, 1)]] Texture2DArray<float4> src5;
[[vk::binding(1, 1)]] [[vk::image_format("rgba16f")]] WTexture2DArray<float4> out6;
[[vk::binding(2, 1)]] [[vk::image_format("rgba16f")]] WTexture2DArray<float4> out7;
[[vk::binding(3, 1)]] [[vk::image_format("rgba16f")]] WTexture2DArray<float4> out8;
[[vk::binding(4, 1)]] [[vk::image_format("rgba16f")]] WTexture2DArray<float4> out9;

groupshared float4 s5[256];
groupshared float4 s6[64];
groupshared float4 s7[16];
groupshared float4 s8[4];

[shader("compute")]
[numthreads(16, 16, 1)]
void main( uint3 lid : SV_GroupThreadID, uint3 wid : SV_GroupID ) {
	let lx = lid.x; let ly = lid.y; let layer = wid.z;
	let gx = 0u; let gy = 0u;
	s5[ ly * 16u + lx ] = src5.Load( int4(int2(uint2( lx, ly )), int(layer), int(0)) );
	GroupMemoryBarrierWithGroupSync();

	if ( lx < 8u && ly < 8u ) {
		let i = ly * 32u + lx * 2u;
		let v = ( s5[ i ] + s5[ i + 1u ] + s5[ i + 16u ] + s5[ i + 17u ] ) * 0.25;
		out6.Store( int3(int2(uint2( gx * 8u + lx, gy * 8u + ly )), int(layer)), v );
		s6[ ly * 8u + lx ] = v;
	}
	GroupMemoryBarrierWithGroupSync();
	if ( lx < 4u && ly < 4u ) {
		let i = ly * 16u + lx * 2u;
		let v = ( s6[ i ] + s6[ i + 1u ] + s6[ i + 8u ] + s6[ i + 9u ] ) * 0.25;
		out7.Store( int3(int2(uint2( gx * 4u + lx, gy * 4u + ly )), int(layer)), v );
		s7[ ly * 4u + lx ] = v;
	}
	GroupMemoryBarrierWithGroupSync();
	if ( lx < 2u && ly < 2u ) {
		let i = ly * 8u + lx * 2u;
		let v = ( s7[ i ] + s7[ i + 1u ] + s7[ i + 4u ] + s7[ i + 5u ] ) * 0.25;
		out8.Store( int3(int2(uint2( gx * 2u + lx, gy * 2u + ly )), int(layer)), v );
		s8[ ly * 2u + lx ] = v;
	}
	GroupMemoryBarrierWithGroupSync();
	if ( lx < 1u && ly < 1u ) {
		let i = ly * 4u + lx * 2u;
		let v = ( s8[ i ] + s8[ i + 1u ] + s8[ i + 2u ] + s8[ i + 3u ] ) * 0.25;
		out9.Store( int3(int2(uint2( gx * 1u + lx, gy * 1u + ly )), int(layer)), v );
		
	}
	GroupMemoryBarrierWithGroupSync();
}
