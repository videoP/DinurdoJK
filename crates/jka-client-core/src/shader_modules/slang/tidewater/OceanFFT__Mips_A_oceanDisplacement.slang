// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/OceanFFT.js:537-581; entry points: main; stage: compute.
// OceanFFT; compute; entries: main; upstream label: Ocean Mips A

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
[[vk::binding(0, 1)]] RWStructuredBuffer<float4> mipSrc;
[[vk::binding(1, 1)]] RWStructuredBuffer<float4> mipMid;
[[vk::binding(2, 1)]] [[vk::image_format("rgba16f")]] WTexture2DArray<float4> out1;
[[vk::binding(3, 1)]] [[vk::image_format("rgba16f")]] WTexture2DArray<float4> out2;
[[vk::binding(4, 1)]] [[vk::image_format("rgba16f")]] WTexture2DArray<float4> out3;
[[vk::binding(5, 1)]] [[vk::image_format("rgba16f")]] WTexture2DArray<float4> out4;
[[vk::binding(6, 1)]] [[vk::image_format("rgba16f")]] WTexture2DArray<float4> out5;

groupshared float4 s1[256];
groupshared float4 s2[64];
groupshared float4 s3[16];
groupshared float4 s4[4];
float4 src( uint c, uint x, uint y ) { return mipSrc[ ( c * 65536u + y * 256u + x ) * 2u + 0u ]; }
[shader("compute")]
[numthreads(16, 16, 1)]
void main( uint3 lid : SV_GroupThreadID, uint3 wid : SV_GroupID ) {
	let lx = lid.x; let ly = lid.y;
	let gx = wid.x; let gy = wid.y; let c = wid.z;
	let x1 = gx * 16u + lx; let y1 = gy * 16u + ly;
	let x0 = x1 * 2u; let y0 = y1 * 2u;
	let v1 = ( src( c, x0, y0 ) + src( c, x0 + 1u, y0 ) + src( c, x0, y0 + 1u ) + src( c, x0 + 1u, y0 + 1u ) ) * 0.25;
	out1.Store( int3(int2(uint2( x1, y1 )), int(c)), v1 );
	s1[ ly * 16u + lx ] = v1;
	GroupMemoryBarrierWithGroupSync();

	if ( lx < 8u && ly < 8u ) {
		let i = ly * 32u + lx * 2u;
		let v = ( s1[ i ] + s1[ i + 1u ] + s1[ i + 16u ] + s1[ i + 17u ] ) * 0.25;
		out2.Store( int3(int2(uint2( gx * 8u + lx, gy * 8u + ly )), int(c)), v );
		s2[ ly * 8u + lx ] = v;
	}
	GroupMemoryBarrierWithGroupSync();

	if ( lx < 4u && ly < 4u ) {
		let i = ly * 16u + lx * 2u;
		let v = ( s2[ i ] + s2[ i + 1u ] + s2[ i + 8u ] + s2[ i + 9u ] ) * 0.25;
		out3.Store( int3(int2(uint2( gx * 4u + lx, gy * 4u + ly )), int(c)), v );
		s3[ ly * 4u + lx ] = v;
	}
	GroupMemoryBarrierWithGroupSync();

	if ( lx < 2u && ly < 2u ) {
		let i = ly * 8u + lx * 2u;
		let v = ( s3[ i ] + s3[ i + 1u ] + s3[ i + 4u ] + s3[ i + 5u ] ) * 0.25;
		out4.Store( int3(int2(uint2( gx * 2u + lx, gy * 2u + ly )), int(c)), v );
		s4[ ly * 2u + lx ] = v;
	}
	GroupMemoryBarrierWithGroupSync();

	if ( lx < 1u && ly < 1u ) {
		let i = ly * 4u + lx * 2u;
		let v = ( s4[ i ] + s4[ i + 1u ] + s4[ i + 2u ] + s4[ i + 3u ] ) * 0.25;
		out5.Store( int3(int2(uint2( gx * 1u + lx, gy * 1u + ly )), int(c)), v );
		mipMid[ ( c * 64u + gy * 8u + gx ) * 2u + 0u ] = v;
	}
}
