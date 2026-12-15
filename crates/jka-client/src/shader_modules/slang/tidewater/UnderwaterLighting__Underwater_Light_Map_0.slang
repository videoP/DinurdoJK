// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/ocean/UnderwaterLighting.js:125-145; entry points: main; stage: compute.
// UnderwaterLighting; compute; entries: main; upstream label: Underwater Light Map 0

#include "djk_shared/tw_frame.slang"


#include "djk_shared/tw_ocean_params.slang"

struct SeaDetailParams {
	float2 offset;
	float gustAmount;
	float slickAmount;
	float streakAmount;
};

struct CausticsParams {
	float strength;
};

struct UnderwaterParams {
	float reach;
};

struct UwMapParams {
	float2 origin0;
	float2 origin1;
	float reach;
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
[[vk::binding(3, 1)]] Texture2D<float4> seaDetailNoise;
[[vk::binding(4, 1)]] ConstantBuffer<SeaDetailParams> seaDetailParams;
[[vk::binding(5, 1)]] Texture2D<float4> causticsFineTex;
[[vk::binding(6, 1)]] Texture2D<float4> causticsBroadTex;
[[vk::binding(7, 1)]] ConstantBuffer<CausticsParams> caustics;
[[vk::binding(8, 1)]] ConstantBuffer<UnderwaterParams> underwater;
[[vk::binding(9, 1)]] ConstantBuffer<UwMapParams> uwMapParams;
[[vk::binding(10, 1)]] [[vk::image_format("rgba16f")]] WTexture2D<float4> uwOutA;
[[vk::binding(11, 1)]] [[vk::image_format("rgba16f")]] WTexture2D<float4> uwOutB;
#include "djk_shared/tw_common_a74bdbf8.slang"

#include "djk_shared/tw_depth_ca6467fa.slang"

#include "djk_shared/tw_hashes_5e5c27b3.slang"

#include "djk_shared/tw_noise_89625dda.slang"

#include "djk_shared/tw_normals_2a135b94.slang"

#include "djk_shared/tw_color_bd4a2737.slang"

#include "djk_shared/tw_surface_0b4dc046.slang"

#include "djk_shared/tw_ocean_79c94119.slang"

#include "djk_shared/tw_seaDetail_9ab15d07.slang"

#include "djk_shared/tw_caustics_73c78328.slang"

#include "djk_shared/tw_surface_attenuation_7ea8f757.slang"

#include "djk_shared/tw_underwater_waves_71bff362.slang"

[shader("compute")]
[numthreads(8, 8, 1)]
void main( uint3 gid : SV_DispatchThreadID ) {
	let xz = ( (float2)(gid.xy) + 0.5 ) * 0.25 + uwMapParams.origin0;
	let lw = underwaterLongWaves( xz, 0.25 );
	uwOutA.Store( int2((uint2)(gid.xy)), float4( lw.height - frame.seaLevel, lw.slope, sat( lw.foam ) ) );
	let dk = causticsDetailK( xz );
	uwOutB.Store( int2((uint2)(gid.xy)), float4( underwaterMeanLevel( xz ) - frame.seaLevel, dk, 0.0, 1.0 ) );
}

