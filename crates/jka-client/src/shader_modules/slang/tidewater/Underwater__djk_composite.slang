// DJK_ROW_MAJOR
// DinurdoJK: Tidewater's underwater composite (src/post/Underwater.js:315-431) scoped to the lens
// medium, the meniscus band, the contact line and the rim (djk_shared/tw_waterline.slang). Below
// the waterline the client's existing Godot submerged fog (ocean_optics.wgsl, JKA_SUBMERGED_FOG)
// stands in for Tidewater's participating medium. It runs here, after the water, so the ray to the
// water's underside is fogged as well; the host skips its pre-water Godot composite for Tidewater.
// Entry points: vs, fs (composite), fs_copy (the scene colour it reads).
#include "djk_shared/tw_wgsl_compat.slang"
#include "djk_shared/tw_client_interface.slang"

// The Godot optics values of this frame (ocean::optics::Uniform).
struct TwDjkFog {
	float4 fog;    // linear colour, absorption distance (JKA units)
	float4 params; // x: darkening distance (JKA units), y: water floor (m, pool plane = 0), z: JKA units per metre
};
[[vk::binding(15, 1)]] ConstantBuffer<TwDjkFog> twDjkFog;
[[vk::binding(16, 1)]] Texture2D<float4> twPostScene;
#if TW_DEPTH_SAMPLES > 1
[[vk::binding(17, 1)]] Texture2DMS<float> twPostDepth;
#else
[[vk::binding(17, 1)]] Texture2D<float> twPostDepth;
#endif

#include "djk_shared/tw_waterline.slang"
#include "djk_shared/tw_sky_irradiance.slang"
[[vk::binding(18,1)]] Texture2D<float4> twPostSkyAtlas;
[[vk::binding(19,1)]] ConstantBuffer<TwSkyEnvironment> twPostSkyEnv;
#include "djk_shared/tw_post_sky.slang"

float3 postSceneSample( float2 uv ) {
	return twPostScene.SampleLevel( smpLinearClamp, uv, 0.0 ).rgb;
}

// Reversed depth. Under MSAA: which 0 (fog distance) is the farthest sample, as the resolved
// colour of a silhouette pixel holds background too and fogging it at the nearest leaves a bright
// outline; which 1 (lens classification) is the nearest, as the host scene copy resolves it.
float postDepthLoad( float2 uv, int which ) {
#if TW_DEPTH_SAMPLES > 1
	uint w, h, n;
	twPostDepth.GetDimensions( w, h, n );
	let p = (int2)(clamp( uv, (float2)(0.0), (float2)(0.9999) ) * float2( float( w ), float( h ) ));
	var d = twSelect( 0.0, 1.0, which == 0 );
	for ( var i = 0; i < TW_DEPTH_SAMPLES; i++ ) {
		let s = twPostDepth.Load( p, i );
		d = twSelect( max( d, s ), min( d, s ), which == 0 );
	}
	return d;
#else
	uint w, h;
	twPostDepth.GetDimensions( w, h );
	let p = (int2)(clamp( uv, (float2)(0.0), (float2)(0.9999) ) * float2( float( w ), float( h ) ));
	return twPostDepth.Load( int3( p, 0 ) );
#endif
}

// ocean_optics.wgsl capture_sample with JKA_SUBMERGED_FOG: Beer-Lambert to five percent over
// the absorption distance, darkened with the eye's depth below the local surface. The whole ray
// of a water pixel is in water (whatever it reaches is in front of or on the surface), clipped to
// the fixed floor; a sky pixel's ray rises out through the surface over the eye.
float3 twSubmergedSceneColor( float2 uv ) {
	let color = postSceneSample( uv );
	let d = postDepthLoad( uv, 0 );
	let dirW = ( mul( float4( underwaterViewRay( uv ), 0.0 ), underwaterParams.camWorld ) ).xyz;
	let sky = d < 1e-7;
	let delta = dirW * twSelect( - underwaterViewZ( max( d, 1e-7 ) ), 1e7, sky );
	let camY = underwaterParams.camPos.y;
	let top = waterQueryCameraState().x;
	var fraction = 1.0;
	if ( delta.y < 0.0 ) {
		fraction = clamp( ( camY - twDjkFog.params.y ) / - delta.y, 0.0, 1.0 );
	} else if ( sky && delta.y > 0.0 ) {
		fraction = clamp( ( top - camY ) / delta.y, 0.0, 1.0 );
	}
	let units = twDjkFog.params.z;
	let water = length( delta ) * fraction * units;
	let eyeDepth = max( top - camY, 0.0 ) * units;
	let ratios = float3( 38.0 / 7.5, 38.0 / 22.0, 1.0 );
	let transmission = exp2( -4.321928 * ratios * water / max( twDjkFog.fog.w, 1.0 ) );
	let downwelling = exp2( -4.321928 * ratios * eyeDepth / max( twDjkFog.params.x, 1.0 ) );
	// r_tidewaterFrozen: everything below lit through the slush (the water's own shader undoes it for the cover)
	return ( color * transmission + twDjkFog.fog.rgb * downwelling * ( 1.0 - transmission ) ) * underwaterParams.iceLight;
}

struct FSIn { float4 pos : SV_Position; [[vk::location(0)]] float2 uv : TEXCOORD0; [[vk::location(1)]] nointerpolation float3 sky : TEXCOORD1; };
[shader("vertex")] FSIn vs( uint i : SV_VulkanVertexID ) {
	let p = float2( float( ( i << 1u ) & 2u ), float( i & 2u ) );
	FSIn o = {};
	o.pos = float4( p * 2.0 - 1.0, 0.000000, 1.0 );
	o.uv = float2( p.x, 1.0 - p.y );
	o.sky = twPostSkyIrradiance();
	return o;
}
[shader("fragment")] float4 fs( FSIn twIn ) : SV_Target0 { return underwaterComposite( twIn.uv, twIn.pos.xy, twIn.sky ); }
[shader("fragment")] float4 fs_copy( FSIn twIn ) : SV_Target0 { return twPostScene.Load( int3( int2( twIn.pos.xy ), 0 ) ); }
