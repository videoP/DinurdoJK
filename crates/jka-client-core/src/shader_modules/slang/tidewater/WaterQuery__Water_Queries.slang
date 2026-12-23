// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/WaterQuery.js:123-153; entry points: main; stage: compute.
// WaterQuery; compute; entries: main; upstream label: Water Queries

#include "djk_shared/tw_frame.slang"


#include "djk_shared/tw_ocean_params.slang"

struct WaterSurfaceParams {
	float amplitude;
	float slopeScale;
	float foamCoverage;
	float foamSharpness;
	float foamScale;
};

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
[[vk::binding(0, 1)]] Texture2DArray<float4> oceanDisplacement;
[[vk::binding(1, 1)]] Texture2DArray<float4> oceanDerivatives;
[[vk::binding(2, 1)]] ConstantBuffer<OceanParams> ocean;
[[vk::binding(3, 1)]] ConstantBuffer<WaterSurfaceParams> waterSurface;
[[vk::binding(4, 1)]] StructuredBuffer<float4> queryInputs;
[[vk::binding(5, 1)]] RWStructuredBuffer<float4> queryResults;
#include "djk_shared/tw_common_a74bdbf8.slang"

#include "djk_shared/tw_depth_ca6467fa.slang"

#include "djk_shared/tw_hashes_5e5c27b3.slang"

#include "djk_shared/tw_noise_89625dda.slang"

#include "djk_shared/tw_normals_2a135b94.slang"

#include "djk_shared/tw_color_bd4a2737.slang"

#include "djk_shared/tw_ocean_79c94119.slang"

#include "djk_shared/tw_surface_attenuation_7ea8f757.slang"

#include "djk_shared/tw_water_query_height_faf26cdd.slang"

[shader("compute")]
[numthreads(64, 1, 1)]
void main( uint3 gid : SV_DispatchThreadID ) {
	let i = gid.x;
	if ( i >= 64u ) { return; }
	let q = queryInputs[ i ];
	let xz = q.xy;
	let h = waterQueryHeightAtXZ( xz );
	let e = 0.35;
	let hx = waterQueryHeightAtXZ( xz + float2( e, 0.0 ) );
	let hz = waterQueryHeightAtXZ( xz + float2( 0.0, e ) );
	let n = normalize( float3( ( h - hx ) / e, 1.0, ( h - hz ) / e ) );
	let seaFloor = -500.0;
	queryResults[ i ] = float4( h, n.x, n.z, seaFloor );
}
