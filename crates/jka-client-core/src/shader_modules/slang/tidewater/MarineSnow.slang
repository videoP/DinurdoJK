// DJK_ROW_MAJOR
#include "djk_shared/tw_wgsl_compat.slang"
#include "djk_shared/tw_frame.slang"
#include "djk_shared/tw_ocean_params.slang"
[[vk::binding(0,0)]] ConstantBuffer<Frame> frame;
[[vk::binding(1,0)]] SamplerState smpLinearRepeat;
[[vk::binding(2,0)]] SamplerState smpLinearClamp;
[[vk::binding(4,0)]] SamplerState smpAnisoRepeat;
#include "djk_shared/tw_common_a74bdbf8.slang"
struct WaterSurfaceParams { float amplitude; float slopeScale; float foamCoverage; float foamSharpness; float foamScale; };
[[vk::binding(0,1)]] StructuredBuffer<float4> waterQueryResults;
[[vk::binding(1,1)]] Texture2DArray<float4> oceanDisplacement;
[[vk::binding(2,1)]] Texture2DArray<float4> oceanDerivatives;
[[vk::binding(3,1)]] ConstantBuffer<OceanParams> ocean;
[[vk::binding(4,1)]] ConstantBuffer<WaterSurfaceParams> waterSurface;
#include "djk_shared/tw_water_query_d976fccc.slang"
#include "djk_shared/tw_ocean_79c94119.slang"
#include "djk_shared/tw_surface_attenuation_7ea8f757.slang"
#include "djk_shared/tw_water_query_height_faf26cdd.slang"
// MarineSnow.js:35-41,72-77. Compact adapter layout, not the engine's MaterialParams.
struct SnowFlash { float3 pos; float on; float3 dir; float pad0; float3 col; float pad1; float2 cone; float2 pad2; };
// DinurdoJK: tint.rgb from r_tidewaterSnowColor (w unused).
struct SnowParams { float3 camPos; float snowOpacity; float box; float pad0; float pad1; float pad2; float4 tint; }; // tint.w: r_tidewaterDepthDarkening
[[vk::binding(5,1)]] ConstantBuffer<SnowFlash> snowFlash;
[[vk::binding(6,1)]] ConstantBuffer<SnowParams> snowParams;
#include "djk_shared/tw_sky_irradiance.slang"
[[vk::binding(7,1)]] Texture2D<float4> twPostSkyAtlas;
[[vk::binding(8,1)]] ConstantBuffer<TwSkyEnvironment> twPostSkyEnv;
#include "djk_shared/tw_post_sky.slang"

// spot profile shared by the shading, the beam and the snow: hot centre, soft edge, faint spill
// (LocalLights spotProfile)
float snowSpotProfile(float cd, float cosInner, float cosOuter) {
	let m = smoothstep( cosOuter, cosInner, cd );
	return max( m * m, smoothstep( cosOuter - 0.55, cosOuter, cd ) * 0.05 );
}
		// hash3 of the reference (sin-fract), in a tiny module of its own
float3 snowHash3(float n) { return frac(sin(float3(n,n+17.13,n+43.71))*float3(43758.5453,22578.1459,19642.3490)); }
struct SnowOut { float4 pos:SV_Position; [[vk::location(0)]] float2 uv:TEXCOORD0; [[vk::location(1)]] float vFade:TEXCOORD1; [[vk::location(2)]] float vDepth:TEXCOORD2; [[vk::location(3)]] float3 vTorch:TEXCOORD3; };
[shader("vertex")] SnowOut vs([[vk::location(0)]] float3 position:POSITION, [[vk::location(1)]] float2 uv:TEXCOORD0, uint instance:SV_VulkanInstanceID) {
    SnowOut o = {};
	let id = float( instance );
	let h = snowHash3( id * 0.7131 );
	let h2 = snowHash3( id * 1.3917 + 5.1 );
	let B = snowParams.box;
	// slow current + sinking, wrapped into the camera box
	let drift = float3(0.05, - 0.012, 0.03) * frame.time + ( h2 - 0.5 ) * ( frame.time * 0.02 );
	let local = ( frac( h + drift / B - snowParams.camPos / B ) - 0.5 ) * B;
	var p = snowParams.camPos + local;
	// orbital sway from the passing swell (decays ~exp(-k z) with depth)
	let depth = max( frame.seaLevel - p.y, 0.0 );
	var sway = (float3)(0.0);
	sway += oceanDisplacement.SampleLevel(smpLinearRepeat, float3(p.xz/ocean.sizes[ 0 ].x, 0), 3.0).xyz * exp(depth * (-TWO_PI/ocean.sizes[ 0 ].x));
	sway += oceanDisplacement.SampleLevel(smpLinearRepeat, float3(p.xz/ocean.sizes[ 1 ].x, 1), 3.0).xyz * exp(depth * (-TWO_PI/ocean.sizes[ 1 ].x));
	p += float3(sway.x, sway.y * 0.5, sway.z) * 0.8;

	// camera-facing quad, 3-8 mm (a few flecks larger)
	let size = lerp( 0.003, 0.008, h2.x * h2.x ) + twSelect( 0.0, 0.008, h2.y > 0.98 );
	let pv0 = mul(float4(p, 1.0), frame.view);
	// fade in the box edges and right in front of the lens (by shrinking)
	let dist = length( local );
	var fade = smoothstep( B * 0.5, B * 0.3, dist ) * smoothstep( 0.08, 0.3, - pv0.z );
	fade *= smoothstep(0.0,0.04,waterQueryHeightAtXZ(p.xz)-p.y);
	// (view-space offset: along the camera's right / up axes in world space)
	let right = float3(frame.view[ 0 ][ 0 ], frame.view[ 1 ][ 0 ], frame.view[ 2 ][ 0 ]);
	let up = float3(frame.view[ 0 ][ 1 ], frame.view[ 1 ][ 1 ], frame.view[ 2 ][ 1 ]);
	let q = position.xy * size * fade;
	o.vFade = fade;
	o.vDepth = depth;
	// flashlight on the speck (per vertex): the backscatter sparkle of a diver's torch; the
	// view leg is attenuated by the underwater composite
	let tv = p - snowFlash.pos;
	let tr2 = max( dot( tv, tv ), 1e-4 );
	let tr = sqrt( tr2 );
	let tspot = snowSpotProfile( dot( tv / tr, snowFlash.dir ), snowFlash.cone.x, snowFlash.cone.y );
	let sigT = frame.waterAbsorption + frame.waterScattering;
	o.vTorch = snowFlash.col * exp( - sigT * tr ) * ( tspot / ( tr2 + 0.15 ) * snowFlash.on * 0.35 );
	// DinurdoJK: no velocity attachment on the opaque color pass.
	let worldPos = p + right * q.x + up * q.y;
    o.pos=mul(float4(worldPos,1.0),frame.viewProj); o.uv=uv; return o;
}
// DinurdoJK: main opaque color pass has only SV_Target0; no velocity/mask attachment.
[shader("fragment")] float4 fs(SnowOut vIn) : SV_Target0 {
	let r = length( vIn.uv - 0.5 ) * 2.0;
	if ( r > 1.0 || vIn.vFade < 0.02 ) { discard; }
	// lit by the light that reaches this depth, slightly greenish-white (organic matter)
	let sigT = frame.waterAbsorption + frame.waterScattering;
	let light = ( frame.sunColor * 0.1 + twPostSkyIrradiance() * 1.2 ) * exp( - sigT * vIn.vDepth * snowParams.tint.w );
	let albedo = ( light + vIn.vTorch ) * snowParams.tint.rgb * lerp( 1.3, 0.8, r ) * snowParams.snowOpacity;


    return float4(albedo,1.0);
}
