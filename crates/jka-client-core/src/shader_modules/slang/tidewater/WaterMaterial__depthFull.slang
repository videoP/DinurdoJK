// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
#include "djk_shared/tw_client_interface.slang"
#ifndef TW_WHALE_WATER
#define TW_WHALE_WATER 0
#endif
// DinurdoJK water variants (tidewater.rs WaterVariant). Each 0 compiles a feature out of `fs`;
// the defaults (all 1) are the always-ready fallback that switches everything at runtime.
// TW_SHOREBREAK 0: no ShoreBreak surf shading (only drawn where no shore field covers the pixel).
// TW_POOL_CLIP 0: no footprint discard (sky-extended pools), so early depth testing stays on.
// TW_PONLAI_SEA 0: Tidewater's own sea lighting only (every r_tidewaterPonlai* off).
// TW_SSR 0: no screen-space reflection march (r_waterReflections 0).
// TW_SSR_MARCH 0: with TW_SSR, no march in this shader, only the lookup of what the flat water reflects,
// traced beforehand at half resolution (r_waterReflectionResolution) or the planar capture. TW_SSR_MIRROR 0: only the march.
// TW_FROZEN 0: no grease-ice / slush layer (r_tidewaterFrozen 0).
// TW_SLICKS 0: no calm streaks (r_tidewaterSlicks 0); default in tw_seaDetail.
// TW_SAILING 0: not a jaPRO sailing map's sea (tw_sailing_sea.slang).
// TW_WIND_FOAM 0: no wind-drawn foam lines (r_tidewaterWindFoam 0, or too little wind).
#ifndef TW_WIND_FOAM
#define TW_WIND_FOAM 1
#endif
#ifndef TW_SHOREBREAK
#define TW_SHOREBREAK 1
#endif
#ifndef TW_POOL_CLIP
#define TW_POOL_CLIP 1
#endif
#ifndef TW_PONLAI_SEA
#define TW_PONLAI_SEA 1
#endif
#ifndef TW_SSR
#define TW_SSR 1
#endif
#ifndef TW_SSR_MARCH
#define TW_SSR_MARCH 1
#endif
#ifndef TW_SSR_MIRROR
#define TW_SSR_MIRROR 1
#endif
#ifndef TW_FROZEN
#define TW_FROZEN 1
#endif
// TW_FROM_BELOW 0: the camera is well above the waves, so no pixel shows the surface's underside
// (viewFromBelow is false there) and that shading compiles out. The seabed seen through the
// water from above is not part of it.
#ifndef TW_FROM_BELOW
#define TW_FROM_BELOW 1
#endif
// TW_ROOM_LIGHT 0: the map has a sun, no room light (default in tw_client_djk_water).
// TW_SEABED 0: water too deep to see anything in it: no bed trace, no scene behind the surface.
#ifndef TW_SEABED
#define TW_SEABED 1
#endif
// TW_NINJA_WAKE 1: the shared Fluid Ninja wake (set with its private source appended, tidewater.rs).
#ifndef TW_NINJA_WAKE
#define TW_NINJA_WAKE 0
#endif
// Source: src/ocean/WaterMaterial.js:151-741; entry points: vs, fs; stage: render.
// Dependencies: WaterSurface.js:26-395; CDLOD.js:19-98; SeaDetail.js:20-84; MeshShader.js:44-387.
// EXTERNAL: replace zero sky stubs; whaleMarks are inactive (all strengths zero), do not port whale gameplay.
// WaterMaterial__depthFull; render; entries: vs, fs; upstream label: water main

#include "djk_shared/tw_frame.slang"


#if TW_WHALE_WATER
struct WhaleMarks {
	float4 marks[6];
};
#endif

#include "djk_shared/tw_ocean_params.slang"

struct CdlodParams {
	float4 morph[12];
};

struct SeaDetailParams {
	float2 offset;
	float gustAmount;
	float slickAmount;
	float foamCover; // the wind's foam lines (tw_wind_foam): mean share of the water, 0 off
	float _pad;
	float2 foamAlong; // unit vector along them
};

struct WaterSurfaceParams {
	float amplitude;
	float slopeScale;
	float foamCoverage;
	float foamSharpness;
	float foamScale;
};

struct MaterialParams1 {
	float3 color;
	float opacity;
	float3 emissive;
	float roughness;
	float metalness;
	float alphaTest;
	float backscatter;
	float sss;
	float refraction;
	float foamIntensity;
	float waterRoughness;
	float reflectionStrength;
	float ssr;
	int debugMode;
	float hullActive;
	// r_tidewaterFrozen: 0 off; on, the base slush covers the sea and this is the floe coverage (TW_FROZEN)
	float frozen;
	float3 crestColor;
	// r_tidewaterFrozenFloeScale: pancake floe size over the study's (TW_FROZEN)
	float floeScale;
	// r_tidewaterFrozen: the calmed sea's wave height (m), for the floes' retreat from the shore
	float waveHeight;
	// Single floats: a float3 would start a new row and make the block 128 bytes.
	float _padFrozen0;
	float _padFrozen1;
	float _padFrozen2;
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
#if TW_WHALE_WATER
[[vk::binding(2, 1)]] ConstantBuffer<WhaleMarks> whaleMarks;
#endif
[[vk::binding(3, 1)]] Texture2DArray<float4> oceanDisplacement;
[[vk::binding(4, 1)]] Texture2DArray<float4> oceanDerivatives;
[[vk::binding(5, 1)]] ConstantBuffer<OceanParams> ocean;
[[vk::binding(6, 1)]] ConstantBuffer<CdlodParams> cdlod;
[[vk::binding(7, 1)]] Texture2D<float4> seaDetailNoise;
[[vk::binding(8, 1)]] ConstantBuffer<SeaDetailParams> seaDetailParams;
[[vk::binding(9, 1)]] Texture2D<float4> waterFoamTex;
[[vk::binding(10, 1)]] ConstantBuffer<WaterSurfaceParams> waterSurface;
[[vk::binding(11, 1)]] StructuredBuffer<float4> waterQueryResults;
[[vk::binding(12, 1)]] ConstantBuffer<MaterialParams1> mat;
[[vk::binding(13, 1)]] Texture2D<float4> waterSceneColor;
[[vk::binding(14, 1)]] Texture2D<float4> waterSceneDepth;
// DinurdoJK: client sky / shadow / pool clip (tw_client_interface.slang implementations).
#include "djk_shared/tw_cloud_shadow.slang"
#define TW_SKY_LIGHT 1
#include "djk_shared/tw_client_djk_water.slang"
[[vk::binding(25, 1)]] ConstantBuffer<DjkWaterGrade> water_grade;
[[vk::binding(26, 1)]] Texture3D<float4> water_grade_lut;
#include "djk_shared/tw_water_grade.slang"
#include "djk_shared/tw_common_a74bdbf8.slang"

#include "djk_shared/tw_depth_ca6467fa.slang"

#include "djk_shared/tw_hashes_5e5c27b3.slang"

#include "djk_shared/tw_noise_89625dda.slang"

#include "djk_shared/tw_normals_2a135b94.slang"

#include "djk_shared/tw_color_bd4a2737.slang"

#include "djk_shared/tw_surface_0b4dc046.slang"

// ---- client-shadow-interface
// Client provides sunShadow (water call was sunShadowPCF).
#include "djk_shared/tw_fresnel_0dce2034.slang"

// ---- waterHelpers

// a refracted sample is usable when it lies this far behind the water surface (view depth, m): objects in
// front of it (the hull you stand in, pier piles) are rejected
static const float WATER_BEHIND = 0.05;
// screen NDC -> uv in the refraction image, which extends past the screen (RefractionPass guard band)
float2 _waterRefrUV( float2 ndc ) {
	let n = ( ndc - float2( 0.000000, -0.300000 ) ) / float2( 1.150000, 1.300000 );
	return clamp( float2( n.x * 0.5 + 0.5, 0.5 - n.y * 0.5 ), (float2)(0.0005), (float2)(0.9995) );
}
float _waterDGGX( float NdH, float a2 ) {
	let d = NdH * NdH * ( a2 - 1.0 ) + 1.0;
	return a2 / ( d * d * PI );
}
float _waterVSmithGGX( float NdL, float NdV, float a2 ) {
	let gv = NdL * sqrt( NdV * NdV * ( 1.0 - a2 ) + a2 );
	let gl = NdV * sqrt( NdL * NdL * ( 1.0 - a2 ) + a2 );
	return 0.5 / max( gv + gl, 1e-5 );
}
// depth via exact texel loads (float depth textures + filtering samplers are unreliable)
float _waterSceneDepthAt( float2 uv ) {
	let size = (float2)(twDimensions( waterSceneDepth ));
	let p = (int2)(clamp( uv, (float2)(0.0), (float2)(0.9999) ) * size);
	return waterSceneDepth.Load( int3(int2(p), int(0)) ).x;
}
// linear view Z of the opaque scene for the reflection march (half float copy: the march is
// bandwidth bound and its thickness tests allow centimetres)
float _waterSceneZAt( float2 uv ) {
	let d = _waterSceneDepthAt( uv );
	// Empty reversed-Z depth is sky, not a reflecting wall at the finite far plane.
	if ( isSky( d ) ) { return -1e30; }
	return - viewDepth( d );
}
float2 _waterProject( float3 p ) {
	let clip = mul( float4( p, 1.0 ), frame.proj );
	let ndc = clip.xy / max( clip.w, 1e-4 );
	return float2( ndc.x * 0.5 + 0.5, ndc.y * -0.5 + 0.5 );
}
// DinurdoJK: a BSP seabed has no terrain heightfield (upstream terrainHeightAt); the opaque depth copy
// stands in. Height of the scene seen through world point P, where it lies behind the water surface
// (view Z surfViewZ) and on screen, else `fallback`.
float _djkSeabedHeightAt( float3 P, float surfViewZ, float fallback ) {
	let uv = _waterProject( ( mul( float4( P, 1.0 ), frame.view ) ).xyz );
	if ( any( uv <= (float2)(0.0) ) || any( uv >= (float2)(1.0) ) ) { return fallback; }
	let d = _waterSceneDepthAt( uv );
	if ( d <= 0.0 || surfViewZ + viewDepth( d ) <= WATER_BEHIND ) { return fallback; }
	return worldFromDepth( uv, d ).y;
}

// --------------------------------------------------------------- screen-space reflection
// March the reflected ray through the opaque depth copy (view space, geometric steps, then a
// short bisection). Returns ( color, weight ): weight fades at screen edges, for rays heading
// back toward the camera and at the end of the search range.
// y0, ry: world height of the start and the ray's rise per metre. A hit beyond 260 m, or below the
// water on a descending ray, is weighted 0, so the march stops once the last miss is there.
float4 _waterSSR( float3 posV, float3 Rv, float y0, float ry ) {
	var hit = false;
	// steps grow with the distance: far away the first ones would all land in the same pixel
	let stepScale = max( - posV.z / 60.0, 1.0 );
	var t = 0.15 * stepScale;
	var dt = 0.25 * stepScale;
	var prevT = 0.0;
	// view Z between the ray and the scene: in front of it at the last miss, behind it at the hit
	var missGap = 1e30;
	var hitGap = 0.0;
	for ( var i = 0; i < 11; i++ ) {
		prevT = t;
		if ( prevT >= 260.0 || ( ry <= 0.0 && y0 + ry * prevT < frame.seaLevel - 0.2 ) ) { break; }
		t += dt;
		dt *= 1.7;
		let p = posV + Rv * t;
		let uv = _waterProject( p );
		if ( uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || p.z > -0.1 ) { break; }
		let sz = _waterSceneZAt( uv );
		// behind the visible surface, within a thickness covering the last step
		if ( p.z < sz && sz - p.z < max( dt * 1.3, max( t * 0.08, 0.3 ) ) ) {
			hit = true;
			hitGap = sz - p.z;
			break;
		}
		// (a miss far behind an object does not bracket the surface)
		missGap = twSelect( 1e30, p.z - sz, p.z >= sz );
	}

	var color = (float3)(0.0);
	var weight = 0.0;
	if ( hit ) {
		// refine between the last miss and the hit
		var a = prevT; var b = t;
		for ( var k = 0; k < 3; k++ ) {
			let m = ( a + b ) * 0.5;
			let p = posV + Rv * m;
			let ahead = p.z - _waterSceneZAt( _waterProject( p ) );
			let behind = ahead < 0.0;
			b = twSelect( b, m, behind );
			hitGap = twSelect( hitGap, - ahead, behind );
			a = twSelect( m, a, behind );
			missGap = twSelect( ahead, missGap, behind );
		}
		// DinurdoJK: upstream stops here. The bracket is still up to 5% of the distance, more than the
		// touch test below allows, so on calm water its error showed as contour stripes of sky. Go to
		// where the two gaps cross, unless that is no closer (the edge of an object).
		let crossT = lerp( a, b, missGap / max( missGap + hitGap, 1e-6 ) );
		let crossV = posV + Rv * crossT;
		let crossGap = abs( _waterSceneZAt( _waterProject( crossV ) ) - crossV.z );
		b = twSelect( b, crossT, crossGap < hitGap );
		let gap = min( crossGap, hitGap );
		let hitT = b;
		let hitV = posV + Rv * b;
		let uv = _waterProject( hitV );
		// after refining, the ray must really touch the surface there (a ray that only passed far
		// behind a thin or distant object is a false hit)
		let touch = smoothstep( max( b * 0.04, 0.4 ), max( b * 0.02, 0.2 ), gap );
		// anything under the surface (seabed seen through the water, submerged hull) is not
		// visible to a reflected ray: those rays run into the next wave instead
		let hitY = ( mul( float4( hitV, 1.0 ), frame.invView ) ).y;
		color = waterSceneColor.SampleLevel( smpLinearClamp, uv, 0.0 ).rgb;
		let edge = smoothstep( 0.0, 0.06, uv.x ) * smoothstep( 1.0, 0.94, uv.x ) * smoothstep( 0.0, 0.06, uv.y ) * smoothstep( 1.0, 0.94, uv.y );
		let facing = smoothstep( 0.5, 0.1, Rv.z ); // rays toward the camera leave the screen
		weight = edge * facing * touch * smoothstep( 260.0, 120.0, hitT ) * smoothstep( frame.seaLevel - 0.15, frame.seaLevel + 0.35, hitY );
	}
	return float4( color, weight );
}

// DinurdoJK: r_underwaterReflections. Upstream's underside mirrors open water only (one colour); in
// a pool the walls, pillars and bed below belong there. Traced off the flat plane or captured beforehand
// (blue-water-gpu/src/under_mirror.rs).
[[vk::binding(28, 1)]] Texture2D<float4> twUnderMirror;         // color * weight, weight
[[vk::binding(29, 1)]] Texture2D<float4> twUnderMirrorDistance; // metres

// `R`: the wave's reflected ray. It ends as far off as the flat water's does, and what is seen there is what
// the flat water shows where that point's mirror image lies.
float4 _djkUnderMirror( float3 pos, float3 R, float2 screenUV, out float dist ) {
	let flatDist = twUnderMirrorDistance.SampleLevel( smpLinearClamp, screenUV, 0.0 ).x;
	let image = mul( float4( pos + float3( R.x, max( - R.y, 0.005 ), R.z ) * flatDist, 1.0 ), frame.viewProj );
	var uv = screenUV;
	if ( image.w > 1e-3 ) { uv = clamp( image.xy / image.w * float2( 0.5, -0.5 ) + 0.5, (float2)(0.001), (float2)(0.999) ); }
	dist = twUnderMirrorDistance.SampleLevel( smpLinearClamp, uv, 0.0 ).x;
	let seen = twUnderMirror.SampleLevel( smpLinearClamp, uv, 0.0 );
	return float4( seen.rgb / max( seen.a, 1e-3 ), seen.a );
}
// DinurdoJK: r_waterReflectionResolution. The same from above, in place of _waterSSR: point `pos + R * distance` is
// seen in the flat water where its mirror image lies.
float4 _djkTopMirror( float3 pos, float3 R, float2 screenUV ) {
	let flatDist = twUnderMirrorDistance.SampleLevel( smpLinearClamp, screenUV, 0.0 ).x;
	let end = pos + float3( R.x, max( R.y, 0.005 ), R.z ) * flatDist;
	let image = mul( float4( end.x, 2.0 * frame.seaLevel - end.y, end.z, 1.0 ), frame.viewProj );
	var uv = screenUV;
	if ( image.w > 1e-3 ) { uv = clamp( image.xy / image.w * float2( 0.5, -0.5 ) + 0.5, (float2)(0.001), (float2)(0.999) ); }
	let seen = twUnderMirror.SampleLevel( smpLinearClamp, uv, 0.0 );
	// (a ray heading down runs into the next wave)
	return float4( seen.rgb / max( seen.a, 1e-3 ), seen.a * smoothstep( -0.06, 0.02, R.y ) );
}

// DinurdoJK: r_waterReflections 2, the renderer's reflected view of the flat water (alpha -1 where only sky is).
[[vk::binding(31, 1)]] Texture2DArray<float4> twPlanar;
// It holds no distances: waves tilt it as if everything reflected were this far off (metres). Flat water
// reads it at its own pixel for any distance.
static const float DJK_PLANAR_DISTANCE = 30.0;
float3 _djkPlanar( float3 pos, float3 R, float2 screenUV, float3 fallback ) {
	let end = pos + float3( R.x, max( R.y, 0.005 ), R.z ) * DJK_PLANAR_DISTANCE;
	let image = mul( float4( end.x, 2.0 * frame.seaLevel - end.y, end.z, 1.0 ), frame.viewProj );
	var uv = screenUV;
	if ( image.w > 1e-3 ) { uv = clamp( image.xy / image.w * float2( 0.5, -0.5 ) + 0.5, (float2)(0.001), (float2)(0.999) ); }
	let seen = twPlanar.SampleLevel( smpLinearClamp, float3( uv, twDjkClip.reflection.x ), 0.0 );
	return lerp( fallback, seen.rgb + fallback * ( 1.0 - clamp( seen.a + 1.0, 0.0, 1.0 ) ), smoothstep( -0.06, 0.02, R.y ) );
}

// DinurdoJK: r_waterReflections 3, the image of the map shader's `tcGen environment` stage, looked up as the
// stock renderer does (bsp_tcgen.slang) but with each wave's own ray.
[[vk::binding(32, 1)]] Texture2D<float4> twMapEnvironment;
float3 _djkMapEnvironment( float3 R ) {
	let uv = ( 0.5 - R.zy * 0.5 ) * twDjkClip.reflection.zw;
	return twMapEnvironment.SampleGrad( smpLinearRepeat, uv, ddx( uv ), ddy( uv ) ).rgb;
}

// DinurdoJK: r_waterReflections 5, the pool's parallax-corrected cubemap (renderer/reflections/water_cubemaps.rs):
// the wave's ray ends on the box around the pool, seen from the probe (Lagarde and Zanuttini 2012).
// Color * coverage and coverage; 0 where only sky is.
[[vk::binding(33, 1)]] TextureCubeArray<float4> twPoolCubemap;
float4 _djkPoolCubemap(float3 pos, float3 R) {
    // A wave's ray heading down sees the horizon: the sky there would show as white streaks indoors.
    let ray = float3(R.x, max(R.y, 0.005), R.z);
    let inverse_ray = 1.0 / float3(abs(ray.x) < 1e-5 ? 1e-5 : ray.x, ray.y, abs(ray.z) < 1e-5 ? 1e-5 : ray.z);
    let pos_dx = ddx(pos); let pos_dy = ddy(pos); let ray_dx = ddx(ray); let ray_dy = ddy(ray);
    // The two nearest probes.
    int2 index = int2(0, 0);
    float2 away = float2(1e9, 1e9);
    let count = int(twDjkClip.cubeBoxes[0].w);
    for (int i = 0; i < count; i++) {
        let d = distance(twDjkClip.cubeBoxes[i * 3].xz, pos.xz);
        if (d < away.x) { away = float2(d, away.x); index = int2(i, index.x); }
        else if (d < away.y) { away.y = d; index.y = i; }
    }
    // Half and half on the border between them.
    let near = count < 2 ? 1.0 : 0.5 + 0.5 * smoothstep(0.0, 0.2, (away.y - away.x) / max(away.x + away.y, 1e-3));
    float4 seen = float4(0.0, 0.0, 0.0, 0.0);
    for (int k = 0; k < 2; k++) {
        let share = k == 0 ? near : 1.0 - near;
        if (share <= 0.0) { break; }
        let at = index[k] * 3;
        let low = twDjkClip.cubeBoxes[at + 1].xyz; let high = twDjkClip.cubeBoxes[at + 2].xyz;
        let origin = clamp(pos, low, high);
        let ends = max((low - origin) * inverse_ray, (high - origin) * inverse_ray);
        let far = min(ends.x, min(ends.y, ends.z));
        let hit = origin + ray * far - twDjkClip.cubeBoxes[at].xyz;
        // (derivatives of the ray's end, without the jumps between probes and between the box's sides)
        let hit_dx = pos_dx + ray_dx * far; let hit_dy = pos_dy + ray_dy * far;
        // The cubes are in the map's axes.
        seen += share * twPoolCubemap.SampleGrad(smpLinearClamp, float4(hit.x, -hit.z, hit.y, float(index[k])),
            float3(hit_dx.x, -hit_dx.z, hit_dx.y), float3(hit_dy.x, -hit_dy.z, hit_dy.y));
    }
    return seen;
}

#if TW_WHALE_WATER
// ---- whaleWater

float2 whaleWater( float2 xz ) {
	var foam = 0.0; var slick = 0.0;
	for ( var i = 0; i < 6; i++ ) {
		let e = whaleMarks.marks[ i ];
		let d = length( xz - e.xy ) / e.z;
		// (outside a mark, or an unused one, core or the amounts are 0)
		if ( d >= 1.0 || e.w == 0.0 ) { continue; }
		let core = 1.0 - smoothstep( 0.2, 1.0, d );
		// churned water breaks up into lumps and streaks with dark water between them, denser
		// toward the middle
		let q = xz * 0.8; let q2 = xz * 2.9;
		let n1 = sin( q.x + sin( q.y * 1.3 ) * 1.7 ) * sin( q.y * 1.1 + sin( q.x * 1.7 ) * 1.4 );
		let n2 = sin( q2.x * 1.1 + sin( q2.y ) * 1.3 ) * sin( q2.y * 0.9 + sin( q2.x * 1.2 ) );
		let lumps = smoothstep( -0.25, 0.55, n1 * 0.7 + n2 * 0.45 + ( 1.0 - d ) * 0.5 );
		foam = max( foam, core * max( e.w, 0.0 ) * lumps * 0.85 );
		slick = max( slick, core * max( - e.w, 0.0 ) );
	}
	return float2( foam, slick );
}

#endif
#include "djk_shared/tw_ocean_79c94119.slang"

#include "djk_shared/tw_surface_attenuation_7ea8f757.slang"
#include "djk_shared/tw_shore_field.slang"
#include "djk_shared/tw_shore_foam.slang"
#include "djk_shared/tw_sb_surface.slang"
#include "djk_shared/tw_ninja_wake.slang"
// ---- cdlod

struct CdlodVertex { float2 worldXZ; float spacing; float morphK; float lod; float size;};

// cdlod.rs break band (twDjkClip.params.w = extra levels, 0 off). Extra levels
// where a crest is breaking now: brkProfile's crest weight of the two break slices,
// from just before the lip throws (tn -0.8..BRK_TE) until it has landed and gone
// (brkProfile fades it over tn 0.6..BRK_TEND), inside the strip around the landing
// contour (cells[n*n] = x shoreward, y seaward reach in metres, cdlod.rs
// break_reach) and breakEdge's 48%. Elsewhere 0: the regular mesh.
float cdlodBreakLevels( float2 p ) {
	let e = twDjkClip.params.w;
	if ( e <= 0. || shoreGrid.domain.w <= 0. ) { return 0.; }
	let uv = abs( sweUV( p ) - .5 );
	if ( max( uv.x, uv.y ) >= .48 ) { return 0.; }
	ShoreSample s;
	float4 wa, wb;
	if ( !beachFrame( p, s, wa, wb ) ) { return 0.; }
	let reach = cells[ uint( shoreGrid.domain.w * shoreGrid.domain.w ) ];
	let sea = SB_LANDING - s.xz.y;
	let strip = smoothstep( -reach.x, .5 - reach.x, sea ) * ( 1. - smoothstep( reach.y - .5, reach.y, sea ) );
	if ( strip <= 0. ) { return 0.; }
	let t = frame.time;
	let z = s.xz.y;
	let crest = brkProfile( s.a, z, t ).z * smoothstep( -.8, BRK_TE, brkTn( s.a, t ) )
		+ brkProfile( s.b, z, t ).z * smoothstep( -.8, BRK_TE, brkTn( s.b, t ) );
	return e * saturate( crest ) * strip;
}

// Morph parameters of LOD `lod`: (start, 1 / span, vertex spacing, -). Break-band
// levels (lod < 0): range r0 / 2^-lod, morph over its outer 17%.
float4 cdlodLevel( int lod ) {
	var m = cdlod.morph[ max( 0, lod ) ];
	if ( lod < 0 ) {
		let r = ( m.x + 1. / m.y ) * exp2( float( lod ) );
		m = float4( .83 * r, 1. / ( .17 * r ), m.z * exp2( float( lod ) ), 0. );
	}
	return m;
}

// LOD distance of a vertex at `w` with `n` break levels.
float cdlodDistance( float2 w, float3 viewPos, float y0, float n ) {
	return length( viewPos - float3( w.x, y0, w.y ) ) * exp2( -n );
}

// Place a point on LOD `lod`'s vertex lattice and morph it toward the next coarser
// lattice, continuing level by level while a level is fully collapsed. The distance
// is divided by 2^n (n = cdlodBreakLevels, or the wake window's twNinjaMeshLevels); a break-band level j < 0 also collapses
// while n < -j, at any distance, so its nodes fold onto the regular mesh until a
// crest breaks there. Every node covering a point computes the same position: the
// cell size (cdlod.rs grid_for) need not be a power of two, so positions are always
// a whole cell number times the spacing, never a sum of steps.
CdlodVertex cdlodPlace( float2 origin, float2 offset, int lod, float3 viewPos, float y0 ) {
	var m = cdlodLevel( lod );
	let h = m.z;
	var w = floor( round( origin / h * 64. ) / 64. + offset / h + 1. / 256. ) * h;
	let n = max( cdlodBreakLevels( w ), twNinjaMeshLevels( w ) );
	var dist = cdlodDistance( w, viewPos, y0, n );
	var spacing = h;
	var morphK = 0.;
	for ( int j = lod; j < 12; j++ ) {
		if ( j != lod ) { m = cdlodLevel( j ); }
		var k = clamp( ( dist - m.x ) * m.y, 0.0, 1.0 );
		if ( j < 0 ) { k = max( k, saturate( float( -j ) - n ) ); }
		if ( j == lod ) { morphK = k; }
		spacing = m.z * ( k + 1.0 );
		if ( k <= 0. ) { break; }
		let cell = round( w / m.z );
		w = ( cell - frac( cell * 0.5 ) * 2.0 * k ) * m.z;
		// A partly collapsed level leaves every coarser level uncollapsed.
		if ( k < 1. ) { break; }
		// Now a vertex of the next level: morph on from its place, as a node of that
		// level does, or the seam between the two opens.
		dist = cdlodDistance( w, viewPos, y0, n );
	}
	CdlodVertex o = {};
	o.worldXZ = w;
	o.spacing = spacing;
	o.morphK = morphK;
	o.lod = float( lod );
	return o;
}

// node.w = lod + 8 + 32 * edges (cdlod.rs node_array). Quarter nodes of a partially
// subdivided parent carry the parent's LOD, so their extra vertices first snap onto
// that lattice. A vertex on an edge whose neighbour is coarser (edges, 4 bits each:
// -x, +x, -z, +z) is placed as that neighbour's vertex, closing the T-junctions the
// break band's LOD bias leaves.
CdlodVertex cdlodMorph( float4 node, float2 grid, float3 viewPos, float y0 ) {
	let packed = int( node.w );
	let lod = ( packed & 31 ) - 8;
	let edges = packed >> 5;
	int coarser = 0;
	if ( grid.x <= 0. ) { coarser = max( coarser, edges & 15 ); }
	if ( grid.x >= 1. ) { coarser = max( coarser, ( edges >> 4 ) & 15 ); }
	if ( grid.y <= 0. ) { coarser = max( coarser, ( edges >> 8 ) & 15 ); }
	if ( grid.y >= 1. ) { coarser = max( coarser, ( edges >> 12 ) & 15 ); }
	var o = cdlodPlace( node.xy, grid * node.z, lod + coarser, viewPos, y0 );
	o.size = node.z;
	return o;
}

#include "djk_shared/tw_seaDetail_9ab15d07.slang"
#if TW_WIND_FOAM
#include "djk_shared/tw_wind_foam.slang"
#endif
#include "djk_shared/tw_ponlai_rain.slang"

// ---- waterSurface

static const float WATER_SHORE_DEEP = 26.0; // m: ShoreWaves' envelope smoothstep( 26, 13, depth ) is 0 beyond

struct WaterSurfaceVertex {
	float3 position;
	float2 lagXZ;
	float height;
	float depth;
	float foam;
	float3 shoreN;
	float shoreFoam;
	float swash;
	float2 surfMask; // clear plunging face, whitewater roller relief (m)
};

// depth of the sea floor below mean sea level at xz (m)
float waterSurfaceSeaDepth( float2 xz ) {
	return 500.0;
}

WaterSurfaceVertex waterSurfaceVertex( float4 node, float2 grid ) {
	const CdlodVertex lod = cdlodMorph( node, grid, frame.cameraPos, 0.0 );
	let worldXZ = lod.worldXZ;
	let spacing = lod.spacing;
	let ground = -500.0;
	let depth = 500.0;

	var disp = (float3)(0.0);
	var foam = 0.0;

	{
		// band-limit to the mesh spacing to avoid aliasing / swimming
		let level = max( log2( spacing * 256.0 / ocean.sizes[ 0 ].x ) + 0.7, 0.0 );
		let att = waterSurfaceCascadeAttenuation( 0, depth );
		let s = oceanDisplacementAt( oceanDisplacement, worldXZ, 0, level );
		disp += s.xyz * att;
		// foam coverage is smooth enough to evaluate per vertex (sampled at a fixed detail level,
		// the displacement sample itself from there on)
		var fv = s.w;
		if ( level < 1.5 ) { fv = oceanDisplacementAt( oceanDisplacement, worldXZ, 0, 1.5 ).w; }
		foam += fv * 0.350000 * att;
	}
	{
		// band-limit to the mesh spacing to avoid aliasing / swimming
		let level = max( log2( spacing * 256.0 / ocean.sizes[ 1 ].x ) + 0.7, 0.0 );
		let att = waterSurfaceCascadeAttenuation( 1, depth );
		let s = oceanDisplacementAt( oceanDisplacement, worldXZ, 1, level );
		disp += s.xyz * att;
		// foam coverage is smooth enough to evaluate per vertex (sampled at a fixed detail level,
		// the displacement sample itself from there on)
		var fv = s.w;
		if ( level < 1.5 ) { fv = oceanDisplacementAt( oceanDisplacement, worldXZ, 1, 1.5 ).w; }
		foam += fv * 0.450000 * att;
	}
	{
		// band-limit to the mesh spacing to avoid aliasing / swimming
		let level = max( log2( spacing * 256.0 / ocean.sizes[ 2 ].x ) + 0.7, 0.0 );
		let att = waterSurfaceCascadeAttenuation( 2, depth );
		let s = oceanDisplacementAt( oceanDisplacement, worldXZ, 2, level );
		disp += s.xyz * att;
		// foam coverage is smooth enough to evaluate per vertex (sampled at a fixed detail level,
		// the displacement sample itself from there on)
		var fv = s.w;
		if ( level < 1.5 ) { fv = oceanDisplacementAt( oceanDisplacement, worldXZ, 2, 1.5 ).w; }
		foam += fv * 0.500000 * att;
	}
	{
		// band-limit to the mesh spacing to avoid aliasing / swimming
		let level = max( log2( spacing * 256.0 / ocean.sizes[ 3 ].x ) + 0.7, 0.0 );
		let att = waterSurfaceCascadeAttenuation( 3, depth );
		let s = oceanDisplacementAt( oceanDisplacement, worldXZ, 3, level );
		disp += s.xyz * att;
		// foam coverage is smooth enough to evaluate per vertex (sampled at a fixed detail level,
		// the displacement sample itself from there on)
		var fv = s.w;
		if ( level < 1.5 ) { fv = oceanDisplacementAt( oceanDisplacement, worldXZ, 3, 1.5 ).w; }
		foam += fv * 0.250000 * att;
	}

	disp *= waterSurface.amplitude;

	let fftHeight = disp.y;
	let beach = shoreDisplacement(worldXZ,disp);
	var shoreN = float3( 0.0, 1.0, 0.0 );
	if (beach.y < 0.999 || abs(beach.x) > 0.001) {
		let gradient = beachVertex(worldXZ+disp.xz,beach,fftHeight,disp.y);
		shoreN = float3(-gradient.x,1.0,-gradient.y);
	}
	var shoreFoam = 0.;
	var swash = 0.0;
	var surfMask = float2(1.0-beach.y, beach.w);



	var total = disp;
	var y = frame.seaLevel + total.y;



	WaterSurfaceVertex o = {};
	o.position = float3( worldXZ.x + total.x, y, worldXZ.y + total.z );
	// DinurdoJK: the Fluid Ninja wake raises the mesh. `height` stays the sea's own (surf shading).
	o.position += twNinjaDisplacement( o.position.xz, spacing );
	o.lagXZ = worldXZ;
	o.height = total.y;
	o.depth = depth;
	o.foam = foam;
	o.shoreN = shoreN;
	o.shoreFoam = shoreFoam;
	o.swash = swash;
	o.surfMask = surfMask;
	return o;
}

struct WaterSurfaceFrag {
	float3 normal;
	float foam;
	float coverage;
	float2 slopes;
	float jacobian;
	float rough;
	float aeration;
	float gust;
	float slick;

};

// extraFoam: foam carried by the water (ShoreSim); simState: ShoreSim.sample() here; surfMask
// (clear face of a plunging wave, whitewater roller relief, from the vertex stage)
WaterSurfaceFrag waterSurfaceFragment( float2 lagXZ, float footprint, float depth, float vertexFoam, float3 shoreN, float shoreFoam, float extraFoam, float4 simState, float2 surfMask, float3 P ) {
	var d = (float4)(0.0);
	let foamSum = simState.x;
	let aeration = simState.x*simState.y;

	// world-space gusts / slicks modulate the short wind waves (non-repeating dark and bright patches)
	let det = seaDetailSample( lagXZ );
	let rough = det.rough;
#if TW_WIND_FOAM
	let lagDx = ddx( lagXZ );
	let lagDy = ddy( lagXZ );
#endif

#if TW_SAILING
	let sailDx = ddx( lagXZ );
	let sailDy = ddy( lagXZ );
	if ( oceanSailing() ) {
		d += sailingDerivativesGrad( oceanDerivatives, smpAniso4Repeat, lagXZ, 0, sailDx, sailDy );
		d += sailingDerivativesGrad( oceanDerivatives, smpAniso4Repeat, lagXZ, 1, sailDx, sailDy );
	} else
#endif
	{
		d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 0 ].x, float(0)) ) * ( waterSurfaceCascadeAttenuation( 0, depth ) );
		d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 1 ].x, float(1)) ) * ( waterSurfaceCascadeAttenuation( 1, depth ) * lerp( 1.0, rough, 0.4 ) );
	}
	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 2 ].x, float(2)) ) * ( waterSurfaceCascadeAttenuation( 2, depth ) * rough );
	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 3 ].x, float(3)) ) * ( waterSurfaceCascadeAttenuation( 3, depth ) * rough );

	d *= waterSurface.amplitude;
	var slopes = float2( d.x / max( d.z + 1.0, 0.2 ), d.y / max( d.w + 1.0, 0.2 ) );

	// Near-field capillary ripples. Within a few metres of the camera a pixel covers less than
	// the finest cascade's texel (~3 cm), so the surface looks glassy. Re-sample that cascade at
	// ~1 m and ~2.3 m tiles (rotated, so they never line up with it) wherever the footprint is
	// small. Damped in slicks with the short wind waves. Explicit LOD: this runs in a branch.
#if TW_FROZEN != 2
	// (lean frozen variant: the slush's own ripples replace these, see twSlush)
	let twNear = smoothstep( 0.04, 0.01, footprint ) * rough;
	if ( twNear > 0.002 ) {
		let c1 = oceanDerivatives.SampleLevel( smpLinearRepeat, float3(float2( lagXZ.x * 0.808028 - lagXZ.y * 0.589145, lagXZ.x * 0.589145 + lagXZ.y * 0.808028 ) * 1.028169, float(3)), max( log2( footprint / 0.003799 ), 0.0 ) );
		let c2 = oceanDerivatives.SampleLevel( smpLinearRepeat, float3(float2( lagXZ.x * -0.538961 - lagXZ.y * 0.842330, lagXZ.x * 0.842330 + lagXZ.y * -0.538961 ) * 0.436620, float(3)), max( log2( footprint / 0.008947 ), 0.0 ) );
		// gradients back into world axes (transpose of the rotation)
		let g1 = c1.xy; let g2 = c2.xy;
		let g = float2( g1.x * 0.808028 - g1.y * -0.589145, g1.x * -0.589145 + g1.y * 0.808028 ) * 0.55 + float2( g2.x * -0.538961 - g2.y * -0.842330, g2.x * -0.842330 + g2.y * -0.538961 ) * 0.35;
		slopes += g * twNear;
	}
#endif
	let foamStrain = oceanFoamStrain();
	let jac = ( d.z * foamStrain + 1.0 ) * ( d.w * foamStrain + 1.0 );


	// base normal: large shoreline waves (per-vertex, can overhang) perturbed by FFT detail
	float3 normal = {};
	var baseNormal = float3( 0.0, 1.0, 0.0 );

	slopes *= 1.0-0.90*surfMask.x;
#if TW_FROZEN != 2
	// The atlas stores normal XZ, the opposite sign of a height derivative.
	slopes -= twRainNormal( P.xz );
#endif
	normal = normalize( shoreN + float3( -slopes.x, 0.0, -slopes.y ) );

	// whitecaps: persistent (per vertex) + fresh where the surface is compressed right now;
	// more of them inside gusts
	let fresh = sat( ( ocean.foamBias - 0.15 - jac ) * 2.0 );
	var whitecaps = vertexFoam + fresh;
	whitecaps = whitecaps * lerp( 0.5, 1.5, det.gust );
	let coverage = sat( whitecaps*(1.0-surfMask.x) * waterSurface.foamCoverage );

#if TW_FROZEN == 2
	// lean frozen variant: no foam shows through the slush
	var foam = foamSum;
#else
	// foam pattern: an irregular bubbly mat thresholded by coverage, so foam grows, tears into
	// lace and dissolves naturally
	let fuv = lagXZ * waterSurface.foamScale + surfMask.x*float2(det.gust,rough)*0.08;
	let p1 = waterFoamTex.Sample( smpAniso4Repeat, fuv );
	// second layer at another scale, rotated, to break repetition
	let r2 = float2( fuv.x * 0.8 - fuv.y * 0.6, fuv.x * 0.6 + fuv.y * 0.8 );
	let p2 = waterFoamTex.Sample( smpAniso4Repeat, r2 * 2.37 + float2( 0.31, 0.77 ) );
	let pattern = p1.x * 0.62 + p2.x * 0.38;
	let thresh = 1.05 - coverage * 1.1;
	let soft = 0.06 + footprint * 0.1;
	let detail = smoothstep( thresh - soft, thresh + soft, pattern ) * ( p1.y * 0.25 + 0.8 );
	// at distance the pattern averages out -> use coverage directly
	let twFar = smoothstep( 0.15, 1.2, footprint );
	var foam = lerp( detail, coverage * 0.85, twFar );
#if TW_WIND_FOAM
	if ( seaDetailParams.foamCover > 0.0 ) {
		foam = max( foam, windFoamLines( lagXZ, lagDx, lagDy, sat( vertexFoam ) ) );
	}
#endif
	foam = max(foam*(1.-surfMask.x),foamSum);
#endif

	WaterSurfaceFrag o = {};


	o.normal = normal;
	o.foam = foam;
	o.coverage = sat(coverage + foamSum);
	o.slopes = slopes;
	o.jacobian = jac;
	o.rough = rough;
	o.aeration = sat( aeration );
	o.gust = det.gust;
	o.slick = det.slick;
	return o;
}

// External sky declarations in tw_client_interface.slang.
#include "djk_shared/tw_water_query_d976fccc.slang"

struct Draw {
	float4x4 model;
	float4x4 prevModel;
	float4 params;  // x: object id, y: user, z: user, w: user
	float4 params2;
};
[[vk::binding(0, 2)]] ConstantBuffer<Draw> draw;

struct VertexIn {
	[[vk::location(0)]] float3 position : TEXCOORD0;
	[[vk::location(1)]] float4 nodeData : TEXCOORD1;
	uint instance : SV_VulkanInstanceID;
	uint vertex : SV_VulkanVertexID;
};

struct VertexData {
	float3 position;
	float3 normal;
	float2 uv;
	float4 color;
	float4x4 model;
	float4x4 prevModel;
	uint instance;
	uint vertex;
	float3 worldOffset;
	float3 prevWorldOffset;
	bool useWorld;
	float3 worldPos;
	float3 worldNormal;
	float3 prevWorldPos;
	float4 nodeData;
};

struct VSOut {
	float4 clip : SV_Position;
	[[vk::location(0)]] float3 worldPos : TEXCOORD0;
	[[vk::location(1)]] float3 normal : TEXCOORD1;
	[[vk::location(2)]] float2 uv : TEXCOORD2;
	[[vk::location(3)]] float4 color : TEXCOORD3;
	[[vk::location(4)]] float4 curClip : TEXCOORD4;
	[[vk::location(5)]] float4 prevClip : TEXCOORD5;
	[[vk::location(6)]] float2 vLagXZ : TEXCOORD6;
	[[vk::location(7)]] float vWaveH : TEXCOORD7;
	[[vk::location(8)]] float vSeaDepth : TEXCOORD8;
	[[vk::location(9)]] float vFoam : TEXCOORD9;
	[[vk::location(10)]] float3 vShoreN : TEXCOORD10;
	[[vk::location(11)]] float vShoreFoam : TEXCOORD11;
	[[vk::location(12)]] float2 vSurfMask : TEXCOORD12;
};


struct FragInput {
	VSOut vs;
	float3 P;
	float3 N;
	float3 V;
	float2 uv;
	float4 color;
	bool front;
	float2 pixel;
};

struct FragResult {
	float4 color;
	float4 velocity;
	float4 mask;
};

float3x3 cofactor3( float4x4 m ) {
	let a = m[ 0 ].xyz; let b = m[ 1 ].xyz; let c = m[ 2 ].xyz;
	return float3x3( cross( b, c ), cross( c, a ), cross( a, b ) );
}

// ---- DinurdoJK r_tidewaterPonlai*: parts of Ponlai's sea lighting (packages/render/ocean/Water.ts,
// SlopeLobe.ts) on the Tidewater surface. frame.ponlaiSea: x PONLAI_* bits, y shared.skyLift, z keyChroma.
static const uint PONLAI_REFLECTION = 1;
static const uint PONLAI_HAZE = 2;
static const uint PONLAI_GLINT = 4;
static const float PONLAI_IOR = 1.333;
// Water.ts BELOW_HORIZON, REFLECTION_BAND.ramp, MOON_UNRESOLVED, MOON_KNEE
static const float PONLAI_BELOW_HORIZON = 0.6;
static const float PONLAI_BAND_RAMP = 0.18;
static const float PONLAI_MOON_UNRESOLVED = 0.7;
static const float PONLAI_MOON_KNEE = 1.5;
// HORIZON_MIP 5 of the 512 x 256 panorama: 32 texels of PI / 256 (a band some 20 degrees high)
static const float PONLAI_HORIZON_WIDTH = 32.0 * PI / 256.0;
static const float PONLAI_PANORAMA_TEXEL = PI / 256.0;

float ponlaiNormalPdf( float x ) { return exp( x * x * -0.5 ) * 0.3989422804; }
float ponlaiNormalCdf( float x ) {
	let z = abs( x ) * 0.7071067812;
	let t = 1.0 / ( z * 0.3275911 + 1.0 );
	let poly = t * ( t * ( t * ( t * ( t * 1.061405429 - 1.453152027 ) + 1.421413741 ) - 0.284496736 ) + 0.254829592 );
	let hc = ( 1.0 - poly * exp( - z * z ) ) * 0.5;
	return x < 0.0 ? 0.5 - hc : 0.5 + hc;
}
float ponlaiSmithG1( float y, float s ) {
	let c = clamp( y, 0.0, 0.9999 );
	let a = c / ( sqrt( 1.0 - c * c ) * s * 1.4142135624 );
	let g = ( a * 3.535 + a * a * 2.181 ) / ( a * 2.276 + a * a * 2.577 + 1.0 );
	return a < 1.6 ? g : 1.0;
}
float ponlaiDGaussian( float NdH, float a2 ) {
	let cos2 = max( NdH * NdH, 1e-6 );
	return exp( - ( 1.0 - cos2 ) / ( cos2 * a2 ) ) / ( a2 * cos2 * cos2 * PI );
}
float ponlaiVSmithGGX( float NdL, float NdV, float a2 ) {
	let gv = NdL * sqrt( NdV * NdV * ( 1.0 - a2 ) + a2 );
	let gl = NdV * sqrt( NdL * NdL * ( 1.0 - a2 ) + a2 );
	return 0.5 / max( gv + gl, 1e-5 );
}
struct PonlaiLobe { float facetFresnel; float lift; float lobeW; float rise; float lobeShadow; };
// SlopeLobe.ts reflectionLobe (REFLECTION_LOBE: slopeScale 1, lift 2, edge 0.05)
PonlaiLobe ponlaiReflectionLobe( float viewVar, float cosV ) {
	let sigmaV = max( sqrt( viewVar ), 1e-5 );
	let m = cosV / sigmaV;
	let cdfM = ponlaiNormalCdf( m );
	let pdfM = ponlaiNormalPdf( m );
	let e1 = cosV * cdfM + sigmaV * pdfM;
	let e2 = cosV * e1 + sigmaV * sigmaV * cdfM;
	let e3 = cosV * e2 + sigmaV * sigmaV * 2.0 * e1;
	let cosVisible = min( e2 / e1, 1.0 );
	let cosSpread = sqrt( max( e3 / e1 - cosVisible * cosVisible, 0.0 ) );
	PonlaiLobe o;
	o.facetFresnel = ( fresnelDielectric( max( cosVisible - cosSpread, 1e-4 ), PONLAI_IOR ) + fresnelDielectric( min( cosVisible + cosSpread, 1.0 ), PONLAI_IOR ) ) * 0.5;
	o.lift = ( cosVisible - cosV ) * 2.0;
	let lobeY = min( cosV + o.lift, 1.0 );
	o.lobeW = sigmaV * 2.0;
	o.lobeShadow = ponlaiSmithG1( lobeY - o.lobeW, sigmaV ) * 0.25 + ponlaiSmithG1( lobeY, sigmaV ) * 0.5 + ponlaiSmithG1( lobeY + o.lobeW, sigmaV ) * 0.25;
	o.rise = max( cosSpread * 2.0, 0.05 );
	return o;
}
// The panorama read over an angular width (Water.ts: log2( width / panoramaTexel ) levels of the
// 512 x 256 panorama) as the CubeUV atlas level of the same texel angle (face texel PI / 2 / size).
float3 ponlaiSkyAt( float3 dir, float width ) {
	return twEnvRadianceAtMip( dir, log2( ( 0.5 * PI ) / max( width, PONLAI_PANORAMA_TEXEL ) ) );
}
float ponlaiLum( float3 c ) { return dot( c, float3( 0.2126, 0.7152, 0.0722 ) ); }

// ---- the haze over the Ponlai sea: VolumetricHaze.ts `apply` and `fogOver` (the sea keeps the haze's
// whole light), over the cached sky's frozen light volumes of its four side faces (capture.rs
// SEA_HAZE_FACES, each face's grid rows SEA_HAZE_ROWS stacked in y), read on the viewer's own ray.
struct PonlaiSeaHaze {
	float4x4 view[ 4 ];   // the faces' world-to-view (+X, -X, +Z, -Z)
	float4x4 projection;  // the grid's projection (every face's)
	float4 slices;        // haze.slices: near, first, growth, log2( growth )
	float4 grid;          // haze.gridSize, haze.far
	float4 switches;      // haze.switches: sky, tricubic, density anti-aliasing, debug
	float4 sigma;         // haze.sigma, w: the band-to-display push
	float4 layer;         // haze.layer, w: the light's read (pre-exposure out, to the atlas's units)
	float4 ground;        // haze.ground
	float4 flags;         // x: 1 with volumes
};
[[vk::binding(16, 1)]] Texture3D<float4> twPonlaiHaze;
[[vk::binding(17, 1)]] ConstantBuffer<PonlaiSeaHaze> twPonlaiHazeParams;
static const float PONLAI_HAZE_FIRST_ROW = 42.0;
static const float PONLAI_HAZE_ROWS = 48.0;

// HazeDepth.ts expShare, meanExtinction; BandMatrix.ts bandToDisplay
float ponlaiExpShare( float x ) { return x < 1e-3 ? 1.0 - x * 0.5 + x * x / 6.0 : ( 1.0 - exp( - x ) ) / max( x, 1e-30 ); }
float3 ponlaiExpShare3( float3 x ) { return float3( ponlaiExpShare( x.x ), ponlaiExpShare( x.y ), ponlaiExpShare( x.z ) ); }
float ponlaiMeanExtinction( float a0, float b0, float3 layer, float3 ground ) {
	let a = max( min( a0, b0 ), 0.0 );
	let b = max( max( a0, b0 ), 0.0 );
	let span = b - a;
	let low = min( a, layer.z );
	let high = min( b, layer.z );
	let under = high - low;
	let density = b > layer.z ? layer.x * ( under / max( span, 1e-30 ) ) : layer.x;
	let exponential = density * exp( - low / layer.y ) * ponlaiExpShare( under / layer.y );
	let ua = a - ground.y;
	let ub = b - ground.y;
	let w2 = ground.z * ground.z;
	let r = sqrt( ua * ua + w2 ) + sqrt( ub * ub + w2 );
	let weight = 1.0 - ( ua + ub ) / max( r, 1e-6 );
	return exponential + ground.x * weight;
}
float3 ponlaiBandToDisplay( float3 t, float s ) {
	let y = dot( t, float3( 0.2126, 0.7152, 0.0722 ) );
	return clamp( t * ( s + 1.0 ) - y * s, 0.0, 1.0 );
}
// VolumetricHaze.ts sliceDepth, sliceCoordinate
float ponlaiSliceDepth( float c ) {
	let s = twPonlaiHazeParams.slices;
	return s.x + s.y * ( exp2( c * s.w ) - 1.0 ) / ( s.z - 1.0 );
}
float ponlaiSliceCoordinate( float z ) {
	let s = twPonlaiHazeParams.slices;
	return log2( max( z - s.x, 0.0 ) * ( s.z - 1.0 ) / s.y + 1.0 ) / s.w;
}
// one trilinear tap at a face's texel coordinate (x, the grid row, the slice), clamped inside its block
float4 ponlaiHazeTap( float3 texel, float block ) {
	let size = float3( twPonlaiHazeParams.grid.x, PONLAI_HAZE_ROWS * 4.0, twPonlaiHazeParams.grid.z );
	let y = clamp( texel.y - PONLAI_HAZE_FIRST_ROW, 0.5, PONLAI_HAZE_ROWS - 0.5 ) + block * PONLAI_HAZE_ROWS;
	return twPonlaiHaze.SampleLevel( smpLinearClamp, float3( texel.x, y, texel.z ) / size, 0.0 );
}
// Where the direction `dir` lies in its face's volume, `reach` metres along it: uvw, and the face's block.
float4 ponlaiHazeAt( float3 dir, float reach ) {
	let P = twPonlaiHazeParams;
	let block = abs( dir.x ) > abs( dir.z ) ? ( dir.x > 0.0 ? 0.0 : 1.0 ) : ( dir.z > 0.0 ? 2.0 : 3.0 );
	let view = mul( float4( dir, 0.0 ), P.view[ uint( block ) ] ).xyz;
	let clip = mul( float4( view, 1.0 ), P.projection );
	let at = min( reach * max( - view.z, 1e-4 ), P.grid.w );
	return float4( clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5, ( ponlaiSliceCoordinate( at ) - 0.5 ) / P.grid.z, block );
}
// The haze's light, averaged over 70 degrees about the viewer. The volumes are frozen: upstream's fog banks and
// cloud shafts drift through them, but here each stood still in its direction, over moving waves and with an
// edge between two faces. As many taps as upstream's tricubic `sampleLight`.
float3 ponlaiHazeLight( float3 dir, float reach ) {
	var sum = float3( 0.0 );
	for ( int i = 0; i < 8; i ++ ) {
		let angle = ( float( i ) - 3.5 ) * 0.1745329;
		let c = cos( angle );
		let s = sin( angle );
		let at = ponlaiHazeAt( float3( dir.x * c - dir.z * s, dir.y, dir.x * s + dir.z * c ), reach );
		sum += ponlaiHazeTap( at.xyz * twPonlaiHazeParams.grid.xyz, at.w ).rgb;
	}
	return sum * 0.125;
}
float3 ponlaiOpacity( float d ) {
	let tau = twPonlaiHazeParams.sigma.xyz * d;
	return ponlaiBandToDisplay( tau * ponlaiExpShare3( tau ), twPonlaiHazeParams.sigma.w );
}
// `colour` seen through the haze along the world direction `dir` over `reach` metres from a camera at
// Ponlai height `originY`: VolumetricHaze.ts `apply` with the sea's whole light, not drifted (the volume's
// alpha, the frozen banks, is left out; its mean is 1)
float3 ponlaiSeaHaze( float3 colour, float3 dir, float reach, float originY ) {
	let P = twPonlaiHazeParams;
	let block = abs( dir.x ) > abs( dir.z ) ? ( dir.x > 0.0 ? 0 : 1 ) : ( dir.z > 0.0 ? 2 : 3 );
	let forward = max( - mul( float4( dir, 0.0 ), P.view[ block ] ).z, 1e-4 );
	let at = min( reach * forward, P.grid.w );
	let lit = ponlaiHazeLight( dir, reach ) * P.layer.w * frame.envIntensity;
	let along = reach * ponlaiMeanExtinction( originY, originY + dir.y * reach, P.layer.xyz, P.ground.xyz );
	let exact = ponlaiOpacity( along );
	let held = ponlaiOpacity( along * ponlaiSliceDepth( ceil( ponlaiSliceCoordinate( at ) ) ) / max( at, 1e-6 ) );
	let opacity = P.switches.z > 0.5 ? exact : held;
	return lerp( colour, lit, opacity );
}

void materialVertex( inout VertexData v, inout VSOut o ) {

	let r = waterSurfaceVertex( v.nodeData, v.position.xz );
	v.useWorld = true;
	v.worldPos = r.position;
	v.worldNormal = float3( 0.0, 1.0, 0.0 );
	o.vLagXZ = r.lagXZ;
	o.vWaveH = r.height;
	o.vSeaDepth = r.depth;
	o.vFoam = r.foam;
	o.vShoreN = r.shoreN;
	o.vShoreFoam = r.shoreFoam;
	o.vSurfMask = r.surfMask;

}

#if TW_FROZEN
// ---------------------------------------------------------------- frozen ocean (r_tidewaterFrozen)
// GLSL Studies ice/06 "Pancake ice with raised rims" (Gokay Aydogan, MIT),
// ice/lib/06_pancake_ice_with_raised_rims.glsl, ported as written where cited: hash / noise2 / fbm
// (13-33), the slush (207-223) over the whole sea, and the floes (39-129, 146-205) in patches.
// DinurdoJK (not in the study):
// - fbm drops each octave toward its mean (0.5) as its cells shrink below the pixel footprint,
//   so the slush does not alias at range;
// - the study's radiances are in its own sun's units: its sun (1.97 1.27 0.69) multiplies albedo
//   directly, so it is a radiance per unit albedo, irradiance / pi. Tidewater's sunColor is the
//   irradiance (its foam: albedo * sun / pi). So the study's sun is sunColor / pi, and its other
//   radiances scale by that sun's luminance over the study's; `shade` is the sea's sun shadow;
// - q (the study's surge-advected point) is lagXZ, drifting downwind at 2.5% of the wind speed.
// Light under the cover: tidewater.rs ICE_LIGHT, the same constant.
static const float TW_ICE_LIGHT = 0.25;
// The base slush covers the whole sea whenever r_tidewaterFrozen is on (the value is the floe coverage).
float twIceLight( float frozen ) { return frozen > 0.0 ? TW_ICE_LIGHT : 1.0; }

float twIceHash( float2 p ) {
	float3 q = frac( p.xyx * float3( 0.1031, 0.11369, 0.13787 ) );
	q += dot( q, q.yzx + 19.19 );
	return frac( ( q.x + q.y ) * q.z );
}
float twIceNoise( float2 p ) {
	float2 i = floor( p );
	float2 f = frac( p );
	f = f * f * ( 3.0 - 2.0 * f );
	return lerp( lerp( twIceHash( i ), twIceHash( i + float2( 1.0, 0.0 ) ), f.x ),
		lerp( twIceHash( i + float2( 0.0, 1.0 ) ), twIceHash( i + 1.0 ), f.x ), f.y );
}
// fp: the pixel footprint in p's units. twist = mat2( 1.68, 1.20, -1.20, 1.68 ) scales by 2.064.
float twIceFbm( float2 p, float fp ) {
	float sum = 0.0;
	float amplitude = 0.53;
	float cell = fp;
	for ( int i = 0; i < 4; i++ ) {
		float keep = 1.0 - smoothstep( 0.35, 0.7, cell );
		float n = 0.5;
		if ( keep > 0.0 ) { n = lerp( 0.5, twIceNoise( p ), keep ); }
		sum += amplitude * n;
		p = float2( 1.68 * p.x - 1.20 * p.y, 1.20 * p.x + 1.68 * p.y ) + float2( 3.2, 7.1 );
		amplitude *= 0.5;
		cell *= 2.0640252;
	}
	return sum;
}

struct TwSlush {
	float2 q;    // study: q
	float clots; // study: clots
	float grain; // study: fbm( q*80 )
	float2 rip;  // study: rip (x, z on the surface)
};

// study 207-215, up to the floe-dependent chips.
TwSlush twSlush( float2 lagXZ, float footprint ) {
	TwSlush o = {};
	o.q = lagXZ + twIceDrift();
	let q = o.q;
	// study main: t = 2 pi fract( uTime / 3 )
	let t = 6.2831853 * frac( frame.time / 3.0 );
	let w = float2( 0.9637709 * q.x - 0.2667314 * q.y, 0.2667314 * q.x + 0.9637709 * q.y ) * float2( 9.0, 28.0 );
	let orbit = float2( cos( t ), sin( t ) );
	o.rip = float2( twIceFbm( w + orbit, footprint * 28.0 ), twIceFbm( w * 1.48 - orbit, footprint * 41.44 ) ) - 0.5;
	let current = q + 0.067 * float2( twIceFbm( q * 7.0, footprint * 7.0 ), twIceFbm( q * 5.0 + 8.0, footprint * 5.0 ) );
	o.clots = twIceFbm( current * 16.0, footprint * 16.0 ) * 0.46 + twIceFbm( current * 4.5, footprint * 4.5 ) * 0.54;
	o.grain = twIceFbm( q * 80.0, footprint * 80.0 );
	return o;
}

// ------------------------------------------------------------------ pancake floes
// study 39-112 (periodic random sequential packing in a 6 m tile, outer radii) and 117-129 (relief),
// in floe units: metres / mat.floeScale (r_tidewaterFrozenFloeScale; 1 = the study's size).
// DinurdoJK: flat discs (the study traces the relief as a height field; the rims show through
// the normal and the self-shadow only), floes present only inside the r_tidewaterFrozen patches.
static const int TW_FLOE_COUNT = 71;
static const float TW_FLOE_TILE = 6.0;
static const float3 TW_PACK_ICE[ TW_FLOE_COUNT ] = {
	float3( -0.38000, -0.62000, 0.81000 ),
	float3( 1.15000, -1.12000, 0.61000 ),
	float3( -1.76000, 0.21000, 0.63000 ),
	float3( 0.90000, 0.74000, 0.73000 ),
	float3( 1.41096, -2.66160, 0.62977 ),
	float3( -2.41693, -0.66212, 0.35156 ),
	float3( -2.58392, -1.71382, 0.64216 ),
	float3( 2.14244, -0.26939, 0.62261 ),
	float3( 0.25189, 2.14944, 0.32919 ),
	float3( -1.60420, 1.64828, 0.70673 ),
	float3( 2.98793, 1.22946, 0.51689 ),
	float3( -0.85765, -2.56352, 0.45353 ),
	float3( -0.65984, 1.13200, 0.28841 ),
	float3( -2.83040, 2.11863, 0.36925 ),
	float3( 0.20472, 1.46041, 0.18102 ),
	float3( -1.57716, -2.07216, 0.33012 ),
	float3( -0.52502, 1.95053, 0.36379 ),
	float3( 2.08924, 0.98146, 0.39468 ),
	float3( -0.12383, -2.55268, 0.24142 ),
	float3( 2.51506, -2.21316, 0.27200 ),
	float3( 0.58206, 2.96233, 0.24657 ),
	float3( 2.28359, 1.81742, 0.28706 ),
	float3( -0.92803, 2.62375, 0.30008 ),
	float3( 2.26330, 2.44246, 0.22533 ),
	float3( 2.42326, -1.51318, 0.32646 ),
	float3( -1.61251, -0.73543, 0.24321 ),
	float3( -0.09458, 0.90024, 0.16776 ),
	float3( 2.73275, -2.67852, 0.22078 ),
	float3( -0.34116, -2.07628, 0.20332 ),
	float3( -0.73879, -1.80951, 0.22445 ),
	float3( -0.22773, -1.61642, 0.15734 ),
	float3( 0.58744, -1.75895, 0.20911 ),
	float3( -1.99466, -2.82688, 0.47403 ),
	float3( -0.74943, 0.51523, 0.27248 ),
	float3( 1.23459, 1.93094, 0.43039 ),
	float3( 0.61658, -2.48115, 0.13755 ),
	float3( 0.57781, 2.53258, 0.14628 ),
	float3( -0.25955, 2.85520, 0.33086 ),
	float3( 2.76022, 2.76619, 0.28492 ),
	float3( 0.63409, -0.13857, 0.14345 ),
	float3( 0.30875, -1.35891, 0.17780 ),
	float3( -0.15814, 0.43234, 0.16153 ),
	float3( 0.18926, -2.05228, 0.17383 ),
	float3( -2.88519, 0.23884, 0.31116 ),
	float3( -2.63835, 2.73458, 0.16235 ),
	float3( -1.89675, -1.12145, 0.15459 ),
	float3( 1.74360, -1.84565, 0.15860 ),
	float3( 1.85640, 2.05068, 0.13570 ),
	float3( -2.53859, 0.75306, 0.13956 ),
	float3( -2.92231, -0.61451, 0.14082 ),
	float3( -2.79408, -2.78795, 0.18827 ),
	float3( 0.78033, -2.19364, 0.13392 ),
	float3( 0.58646, 1.70510, 0.20590 ),
	float3( 1.92437, -1.29311, 0.14122 ),
	float3( 2.64265, -1.05000, 0.14899 ),
	float3( -1.41376, -1.16578, 0.13979 ),
	float3( -2.29003, 2.53036, 0.21478 ),
	float3( -2.87734, -0.30768, 0.13888 ),
	float3( -0.19422, 1.39319, 0.16751 ),
	float3( 1.03194, -0.30920, 0.15650 ),
	float3( 2.50663, 0.47582, 0.18851 ),
	float3( 1.83173, 2.46442, 0.13518 ),
	float3( 2.26647, -2.68376, 0.16839 ),
	float3( -1.09041, -1.51449, 0.13994 ),
	float3( -1.08133, 0.87748, 0.14733 ),
	float3( 2.30570, 2.88227, 0.16561 ),
	float3( 0.30492, -2.65363, 0.16581 ),
	float3( 1.76733, 1.44175, 0.14683 ),
	float3( -1.74300, -1.52468, 0.13851 ),
	float3( -1.86000, 2.52561, 0.15559 ),
	float3( -2.33298, 0.96675, 0.13764 )
};
// DinurdoJK: the floes that can touch each cell of an 8 x 8 grid over the tile (the tile wrapped
// to -3..3), three 32-bit masks per cell, row-major from (-3, -3): every floe with an image within
// r + .55 (+.01) of the cell, so the cell's list gives what the study's loop over all 71 gives
// (its other floes all `continue`), in the same order. 10.5 floes per cell on average, 16 at most.
// Generated from the table above.
static const uint TW_FLOE_CELLS[ 192 ] = {
	0x0808A040u, 0x01041041u, 0x00000022u,
	0x00408840u, 0x01041001u, 0x00000020u,
	0x30448800u, 0x00000021u, 0x00000020u,
	0xF0548900u, 0x00000428u, 0x00000004u,
	0xD0140910u, 0x00080438u, 0x00000004u,
	0x80100012u, 0x20084418u, 0x00000004u,
	0x09880010u, 0x60004040u, 0x00000002u,
	0x09882050u, 0x60045041u, 0x00000002u,
	0x09088060u, 0x00442001u, 0x00000010u,
	0x22008860u, 0x80802001u, 0x00000010u,
	0x72048841u, 0x80802001u, 0x00000010u,
	0xF0048801u, 0x80000508u, 0x00000004u,
	0xF0140813u, 0x00080508u, 0x00000004u,
	0x80100012u, 0x00284508u, 0x00000004u,
	0x09080052u, 0x40604000u, 0x00000000u,
	0x09080052u, 0x40644000u, 0x00000000u,
	0x030080E4u, 0x02422000u, 0x00000010u,
	0x02008065u, 0x80822000u, 0x00000010u,
	0x72008045u, 0x80802000u, 0x00000010u,
	0xF0000003u, 0x80800500u, 0x00000000u,
	0xD0000003u, 0x08000580u, 0x00000000u,
	0x80000093u, 0x08284180u, 0x00000000u,
	0x010800D2u, 0x08604000u, 0x00000000u,
	0x010800E2u, 0x02624000u, 0x00000000u,
	0x020000E4u, 0x12422800u, 0x00000000u,
	0x02000065u, 0x02822800u, 0x00000000u,
	0x02000005u, 0x00802002u, 0x00000000u,
	0x0000000Du, 0x00000382u, 0x00000000u,
	0x0000000Bu, 0x08000380u, 0x00000000u,
	0x0000008Bu, 0x08200080u, 0x00000000u,
	0x0100008Au, 0x18600000u, 0x00000000u,
	0x010000E2u, 0x12620800u, 0x00000000u,
	0x000206A4u, 0x12030800u, 0x00000040u,
	0x02000625u, 0x02010802u, 0x00000041u,
	0x06001205u, 0x00000202u, 0x00000001u,
	0x0400520Du, 0x04000282u, 0x00000001u,
	0x04005009u, 0x0C000282u, 0x00000000u,
	0x0002008Bu, 0x08000080u, 0x00000000u,
	0x00020488u, 0x18000800u, 0x00000008u,
	0x000204A0u, 0x12030800u, 0x00000000u,
	0x00222604u, 0x10010800u, 0x00000040u,
	0x00003604u, 0x00010802u, 0x00000041u,
	0x04011204u, 0x04000202u, 0x00000001u,
	0x0401530Du, 0x04100202u, 0x00000001u,
	0x04015108u, 0x04100206u, 0x00000000u,
	0x00224108u, 0x00108004u, 0x00000008u,
	0x00220488u, 0x10008004u, 0x00000008u,
	0x00222480u, 0x10018800u, 0x00000048u,
	0x00A02600u, 0x01001041u, 0x00000060u,
	0x00402600u, 0x01001001u, 0x00000060u,
	0x00411200u, 0x04000020u, 0x00000021u,
	0x04415308u, 0x04100030u, 0x00000001u,
	0x04115108u, 0x04100034u, 0x00000000u,
	0x00324118u, 0x20108014u, 0x00000008u,
	0x00A22418u, 0x20008044u, 0x0000000Au,
	0x00A22400u, 0x21009040u, 0x0000000Au,
	0x08A02600u, 0x01041041u, 0x00000022u,
	0x00402A00u, 0x01041001u, 0x00000020u,
	0x00450A00u, 0x00000021u, 0x00000020u,
	0x00550B00u, 0x00000030u, 0x00000004u,
	0x00150910u, 0x0010003Cu, 0x00000004u,
	0x00900110u, 0x2010801Cu, 0x00000004u,
	0x08A82010u, 0x60008044u, 0x00000002u,
	0x08A82410u, 0x61049041u, 0x00000002u
};
float twSq( float x ) { return x * x; }

// study relief: x height, y rim, z edge (inside > 0). fp: pixel footprint, floe units.
float3 twFloeRelief( float2 d, float r, float seed, float fp ) {
	let p = d + seed * 13.0;
	let a = twIceFbm( p * ( 4.0 / r * 0.48 ), fp * ( 4.0 / r * 0.48 ) );
	let s = twIceFbm( p * 15.0, fp * 15.0 );
	let crush = smoothstep( 0.28, 0.74, twIceFbm( p * 2.8 + 9.0, fp * 2.8 ) + 0.16 * ( seed - 0.5 ) );
	let edge = r * ( 0.953 - 0.21 * max( 0.0, a - 0.44 ) - 0.052 * s - 0.07 * crush * crush ) - length( d );
	let width = ( 0.022 + r * 0.124 ) * ( 0.51 + 0.75 * crush + 0.39 * a );
	let rim = exp( - twSq( ( edge / width - 0.76 ) * 1.59 ) );
	let crest = rim * ( 0.07 + 1.19 * s ) * ( 0.32 + 0.83 * crush );
	let h = ( 0.006 + 0.013 * r ) * ( 0.76 + 0.42 * seed ) + 0.007 * ( a - 0.5 ) + width * 0.49 * crest + 0.004 * s;
	return float3( h * smoothstep( 0.0, width * 0.51, edge ), rim * ( 0.35 + 0.65 * crush ), edge );
}

// DinurdoJK patches: two octaves of value noise (25 m, 11 m), floes where they pass the
// r_tidewaterFrozen threshold. Evaluated per candidate floe, so kept to two noise lookups.
float twFloeField( float2 world ) {
	let n = twIceNoise( world * ( 1.0 / 25.0 ) ) * 0.65 + twIceNoise( world * ( 1.0 / 11.0 ) + 7.3 ) * 0.35;
	return sat( ( n - 0.5 ) * 2.4 + 0.5 );
}

// DinurdoJK: q drifts downwind at 2.5% of the wind speed.
float2 twIceDrift() { return frame.windDir * ( 0.025 * frame.windSpeed * frame.time ); }

// DinurdoJK (not in the study): floes shrink away toward the shore, where the surf breaks them.
// Full size over 3 wave heights + 2 m of water, none over 1.3 wave heights + 0.5 m (waves break
// at about 0.8 of the depth). The bed is the opaque depth copy along the view ray through the floe
// centre on the still surface; a hit more than 60 m from it (open sea, the far side of a bay)
// counts as deep water, as does no hit.
float twFloeShore( float2 centre ) {
	let P = float3( centre.x, frame.seaLevel, centre.y );
	let pV = ( mul( float4( P, 1.0 ), frame.view ) ).xyz;
	let uv = _waterProject( pV );
	if ( any( uv <= (float2)(0.0) ) || any( uv >= (float2)(1.0) ) ) { return 1.0; }
	let d = _waterSceneDepthAt( uv );
	if ( d <= 0.0 || pV.z + viewDepth( d ) <= WATER_BEHIND ) { return 1.0; }
	let hit = worldFromDepth( uv, d );
	if ( length( hit.xz - P.xz ) > 60.0 ) { return 1.0; }
	let H = mat.waveHeight;
	return smoothstep( 1.3 * H + 0.5, 3.0 * H + 2.0, frame.seaLevel - hit.y );
}

struct TwFloes {
	float alpha;  // floe over the pixel (antialiased; the packing density at range)
	float nearby; // study: nearby (floe units)
	float shade;  // study: shade (the floes' shadows on the slush)
	float2 d;     // study: loc (flat: the pixel's offset from the floe centre)
	float2 c;     // study: best.c
	float r;
	float seed;
	float k;      // shore scale of that floe (1 offshore)
};

// study 146-179 without the height-field trace.
TwFloes twFloes( float2 q, float footprint, float3 L ) {
	TwFloes o = {};
	o.nearby = 1.0;
	o.shade = 1.0;
	o.r = 0.5;
	o.seed = 0.5;
	o.k = 1.0;
	let S = max( mat.floeScale, 0.05 );
	let p = q / S;
	let fp = max( footprint / S, 1e-4 );
	let thr = ( 1.0 - sat( mat.frozen ) ) * 1.1 - 0.05;
	// floes smaller than a few pixels: the packing's area share (0.51) over the patches (ours)
	let far = smoothstep( 0.15, 0.6, fp );
	let Lxz = float2( L.x, L.z );
	let Ly = max( L.y, 0.05 );
	let drift = twIceDrift();
	float best = -1e9;
	if ( far < 1.0 ) {
		let pw = p - TW_FLOE_TILE * floor( ( p + 3.0 ) / TW_FLOE_TILE );
		let cell = clamp( int2( floor( ( pw + 3.0 ) * ( 8.0 / TW_FLOE_TILE ) ) ), int2( 0, 0 ), int2( 7, 7 ) );
		let cellBase = ( cell.y * 8 + cell.x ) * 3;
		for ( int word = 0; word < 3; word++ ) {
		uint bits = TW_FLOE_CELLS[ cellBase + word ];
		while ( bits != 0u ) {
			let i = word * 32 + int( firstbitlow( bits ) );
			bits &= bits - 1u;
			let b = TW_PACK_ICE[ i ];
			let c = b.xy + TW_FLOE_TILE * round( ( p - b.xy ) / TW_FLOE_TILE );
			let d = p - c;
			let r = b.z;
			if ( dot( d, d ) > twSq( r + 0.55 ) ) { continue; }
			if ( twFloeField( c * S ) <= thr ) { continue; }
			// toward the shore the floe is the same floe scaled down by k: evaluated at d / k
			let k = twFloeShore( c * S - drift );
			if ( k < 0.05 ) { continue; }
			let dk = d / k;
			let seed = twIceHash( c );
			var gap = length( dk ) - 0.89 * r;
			if ( abs( gap ) < 0.23 ) { gap = - twFloeRelief( dk, r, seed, fp / k ).z; }
			gap *= k;
			o.nearby = min( o.nearby, gap );
			let reach = ( 0.023 + 0.08 * r ) / Ly;
			let along = clamp( dot( dk, - Lxz ) / max( dot( Lxz, Lxz ), 1e-4 ), 0.0, reach );
			o.shade = min( o.shade, smoothstep( -0.047, 0.046, ( length( dk + along * Lxz ) - r * 0.874 ) * k ) );
			if ( - gap > best ) { best = - gap; o.d = dk; o.c = c; o.r = r; o.seed = seed; o.k = k; }
		}
		}
	}
	let near = smoothstep( - fp, fp, best );
	var field = 0.0;
	if ( far > 0.0 ) { field = smoothstep( thr - 0.1, thr + 0.1, twFloeField( q ) ) * twSq( twFloeShore( q - drift ) ); }
	o.alpha = lerp( near, 0.51 * field, far );
	o.nearby = lerp( o.nearby, 1.0, far );
	o.shade = lerp( o.shade, 1.0, far );
	if ( far >= 1.0 ) { o.d = (float2)(0.0); }
	return o;
}

// study 183-205 on a flat disc. Its sun (1.97 1.27 0.69) is sunColor / pi; its other radiances
// are scaled by e.
float3 twFloeShade( TwFloes f, float footprint, float3 Nwave, float3 V, float3 L, float seaShadow, float e ) {
	let S = max( mat.floeScale, 0.05 ) * f.k;
	let fp = max( footprint / S, 1e-4 );
	let loc = f.d;
	let h = twFloeRelief( loc, f.r, f.seed, fp );
	let Lxz = float2( L.x, L.z );
	float2 grad = (float2)(0.0);
	float sh = 1.0;
	// LOD (ours): the rim's slopes where a rim (about 0.05 floe units) spans a few pixels, its
	// self-shadow (9 relief evaluations) only right at the camera. The study's gradient is central
	// ( relief( loc + x ) - relief( loc - x ) ) / ( .002 + 2e ); this is the forward difference from h
	// over the same denominator's half, two evaluations instead of four.
	let detail = 1.0 - smoothstep( 0.006, 0.015, fp );
	if ( detail > 0.0 ) {
		let x = float2( 0.003, 0.0 );
		grad = float2( twFloeRelief( loc + x, f.r, f.seed, fp ).x - h.x,
			twFloeRelief( loc + x.yx, f.r, f.seed, fp ).x - h.x ) / ( 0.001 + 0.003 ) * detail;
		let near = 1.0 - smoothstep( 0.002, 0.004, fp );
		if ( near > 0.0 ) {
			for ( int j = 1; j <= 9; j++ ) {
				let l = 0.008 * float( j * j );
				sh = min( sh, smoothstep( -0.012, 0.012, h.x + l * L.y - twFloeRelief( loc + l * Lxz, f.r, f.seed, fp ).x ) );
			}
			sh = lerp( 1.0, sh, near );
		}
	}
	let a = loc + f.c;
	let salt = twIceFbm( a * 8.0, fp * 8.0 );
	let grains = twIceFbm( a * 98.0, fp * 98.0 );
	let g2 = lerp( 0.5, twIceNoise( a * 145.0 + 3.0 ), 1.0 - smoothstep( 0.35, 0.7, fp * 145.0 ) );
	let tilt = ( float2( grains, g2 ) - 0.5 ) * ( 0.054 + 0.61 * h.y );
	let ws = float2( Nwave.x, Nwave.z ) / max( Nwave.y, 0.05 );
	let N = normalize( float3( ws.x - grad.x + tilt.x, 1.0, ws.y - grad.y + tilt.y ) );
	let wet = smoothstep( 0.001, 0.023, h.x + 0.003 * ( grains - 0.5 ) );
	let crust = 0.35 * salt + 0.52 * twIceFbm( a * 2.8, fp * 2.8 ) + 0.13 * twIceFbm( a * 26.0, fp * 26.0 ) + 0.085 * ( grains - 0.5 );
	var frost = smoothstep( 0.25, 0.72, crust + 0.46 * h.y + 0.27 * ( f.seed - 0.54 ) );
	frost *= 0.33 + 0.67 * wet;
	var albedo = lerp( float3( 0.102, 0.243, 0.284 ), float3( 0.84, 0.93, 0.96 ), frost );
	albedo *= ( 0.34 + 0.66 * wet ) * ( 0.91 + 0.18 * grains );
	let sun = frame.sunColor * ( INV_PI * seaShadow ); // the study's sun
	var col = albedo * ( float3( 0.147, 0.223, 0.299 ) * e + sun * max( dot( N, L ), 0.0 ) * ( 0.11 + 0.89 * sh ) );
#if TW_ROOM_LIGHT
	if ( twInRoom() ) { col += albedo * twRoomHere.rgb; }
#endif
	col += float3( 0.063, 0.107, 0.123 ) * h.y * ( 0.35 + 0.65 * wet ) * ( 0.45 + 0.55 * sh ) * e;
	col += float3( 0.017, 0.035, 0.051 ) * ( 1.0 - frost ) * wet * e;
	col += sun * pow( max( 0.0, dot( N, normalize( V + L ) ) ), 92.0 ) * ( 0.32 - 0.21 * frost ) * sh;
	return col;
}

// study 207-223 (the slush, with the floes' contact and shadows), then the floes over it.
// Nwave: the FFT wave's normal (the study's -nw). seaShadow: the sea's sun shadow.
float3 twIceShade( TwSlush s, TwFloes f, float footprint, float3 Nwave, float3 V, float3 L, float seaShadow ) {
	// the study's sun is sunColor / pi; e: its luminance over the study sun's (1.3807)
	var e = dot( frame.sunColor, float3( 0.2126, 0.7152, 0.0722 ) ) * ( INV_PI / 1.3807 );
#if TW_ROOM_LIGHT
	if ( twInRoom() ) { e = dot( twRoomHere.rgb, float3( 0.2126, 0.7152, 0.0722 ) ); }
#endif
	let shade = f.shade * seaShadow;
	let ws = float2( Nwave.x, Nwave.z ) / max( Nwave.y, 0.05 );
	let N = normalize( float3( ws.x + s.rip.x * 0.27, 1.0, ws.y + s.rip.y * 0.59 ) );
	let R = reflect( - V, N );
	let contact = 1.0 - smoothstep( -0.045, 0.085, f.nearby );
	let chips = smoothstep( 0.598, 0.757, s.clots + 0.21 * ( s.grain - 0.5 ) + 0.083 * contact );
	let slush = smoothstep( 0.44, 0.7, s.clots );
	var col = lerp( float3( 0.005, 0.017, 0.023 ), float3( 0.044, 0.093, 0.098 ), slush ) * e;
	col += float3( 0.068, 0.107, 0.155 ) * ( 0.09 + pow( max( 1.0 - R.y, 0.0 ), 3.0 ) * 3.0 ) * e;
	let RdL = max( dot( R, L ), 0.0 );
	col += frame.sunColor * INV_PI * ( 2.5 * pow( RdL, 151.0 ) + 0.24 * pow( RdL, 25.0 ) ) * shade;
	col += chips * float3( 0.21, 0.29, 0.35 ) * ( 0.48 + 0.61 * shade ) * e;
	col += float3( 0.027, 0.085, 0.096 ) * exp( - max( f.nearby, 0.0 ) * 40.0 ) * ( 0.8 + 0.8 * s.rip.x ) * e;
	col *= ( 0.48 + 0.52 * shade ) * ( 0.43 + 0.57 * ( 1.0 - contact ) );
	if ( f.alpha > 0.0 ) { col = lerp( col, twFloeShade( f, footprint, Nwave, V, L, seaShadow, e ), f.alpha ); }
	return col;
}

// The light the cover passes, seen from below (DinurdoJK, not in the study): slush clots and chips
// pass less, a floe least.
float twIceThrough( TwSlush s, TwFloes f ) {
	let slush = smoothstep( 0.44, 0.7, s.clots );
	let chips = smoothstep( 0.598, 0.757, s.clots + 0.21 * ( s.grain - 0.5 ) );
	return lerp( lerp( 0.35, 0.12, sat( slush + chips ) ), 0.05, f.alpha );
}
#endif

void materialSurface( FragInput twIn, inout Surface s ) {

}

void materialOutput( FragInput twIn, Surface s, inout FragResult r ) {

	let pos = twIn.P;
	let screenUV = twIn.pixel * frame.invResolution;
	let posV = ( mul( float4( pos, 1.0 ), frame.view ) ).xyz;
	let lagXZ = twIn.vs.vLagXZ;
	let vDepth = twIn.vs.vSeaDepth;
	let vHeight = twIn.vs.vWaveH;
	// footprint of this pixel on the surface (m) — for filtering / roughness (uniform control flow)
	let footprint = max( length( fwidth( lagXZ ) ), 1e-4 );


	let toCam = frame.cameraPos - pos;
	let dist = length( toCam );
	let V = toCam / dist;
	let L = frame.sunDir;
	// the sun light reaching the surface: sun colour x shadow maps (three's direct light), x clouds,
	// x the island's own shadow (heightfield horizon: the shadow map's range is too short to hold it)
	// (5-tap PCF: the waves break up any penumbra detail the contact-hardening filter would add)
	let keyShadow = sunShadow( pos, float3( 0.0, 1.0, 0.0 ), twIn.pixel );
	var sunLight = frame.sunColor * keyShadow;
#if TW_PONLAI_SEA
	let ponlaiBits = uint( frame.ponlaiSea.x + 0.5 );
#else
	let ponlaiBits = 0u;
#endif
	let keyChroma = frame.ponlaiSea.z;



	// A dry cell carries the bed elevation in VIEW. Clip on fluid thickness,
	// independent of CDLOD interpolation and the height of the next crest.
#if TW_SHOREBREAK
	let shore = shoreAt(pos.xz);
#else
	// What shoreAt returns outside the shore field (the open-water variant is drawn only there).
	let shore = float4( 0.0, 1.0, 0.0, -20.0 );
#endif
	let wetBand = smoothstep(.75,.98,1.-shore.y);
	float4 swash = float4(10.,0.,0.,0.);
	float4 crestGeom = float4(0.,0.,0.,0.);
	float4 simState = float4(0.,0.,0.,0.);
	float4 sunPath=0., section=0.;
	float3 faceN = float3(0.,1.,0.);
	float clear=1.,turb=0.,shoreZ=-40.,crestFoam=0.,edgeCoverage=1.;
	float2 bankDir=float2(0.,1.),flowUV=pos.xz;
#if TW_SHOREBREAK
	if(shore.y<1.) {
		swash=uSweView.SampleLevel(smpLinearClamp,sweUV(pos.xz),0);
		if(shore.w>=0.) {
			float edge=.0009+sb_vnoise(pos.xz*41.)*.0016*(1.-smoothstep(.012,.03,footprint))
				+sb_vnoise(pos.xz*7.)*.0018*(1.-smoothstep(.07,.2,footprint));
			edgeCoverage=smoothstep(max(.00015,edge-.0007),edge+max(.0025,fwidth(swash.x)),swash.x);
			if(edgeCoverage<.001) discard;
		}
		crestGeom=beachCrest(pos.xz,vHeight-swash.w,faceN,clear,bankDir,shoreZ,crestFoam,sunPath,section);
		if(shore.z>.0001 || crestFoam>0.) {
			simState=surfaceFoam(float3(pos.x,vHeight,pos.z),frame.time,crestFoam,bankDir,shoreZ,flowUV,turb);
			float sweFoam=1.-(1.-simState.x)/max(1.-simState.w,1.e-3);
			simState.x=1.-(1.-saturate(sweFoam)*clear)*(1.-simState.w);
			simState.y*=clear;
			turb=clamp(turb,0.,2.)*clear;
		}
	}
#endif
	let thickness=lerp(10.,swash.x,wetBand);
	let frontD=thickness*6.;
	let uprush=smoothstep(.1,.6,dot(swash.yz,bankDir));
	let lipW=(1.-smoothstep(0.,.14,frontD))*uprush;
	let faceBlend=smoothstep(.05,.18,vHeight-swash.w)*smoothstep(.12,.7,crestGeom.y)*smoothstep(.04,.20,length(faceN.xz));
	let surf = waterSurfaceFragment(lagXZ, footprint, vDepth, twIn.vs.vFoam, lerp(normalize(twIn.vs.vShoreN),faceN,.48*faceBlend), 0., 0., simState, twIn.vs.vSurfMask, pos);
	var foam = surf.foam;
	// the whale's churned white water and flat fluke-print slick (WhaleWater.js)
	#if TW_WHALE_WATER
	let whaleW = whaleWater( pos.xz );
#else
	let whaleW = (float2)(0.0);
#endif
	foam = max( foam, whaleW.x );
#if TW_NINJA_WAKE
	let ninjaWake = twNinjaWakeAt( pos.xz, frame.time );
	foam = max( foam, ninjaWake.z );
#else
	let ninjaWake = (float3)(0.0);
#endif

	// Which medium is the view ray in before it reaches this fragment? The water surface is a closed
	// interface: a front face (its air side towards the camera) is seen from the air, a back face from
	// the water. For the visible (nearest) fragment this is the medium the ray starts in at the near
	// clip plane, which is exactly how the clip plane slices the water. The winding can't be trusted
	// in folds of the choppy / breaking surface: there, and well above or below the surface, the
	// camera's own medium decides.
#if TW_FROM_BELOW
	let camH = frame.cameraPos.y - waterQueryCameraState().x;
	let folded = surf.jacobian < 0.1;
	let nearSurface = abs( camH ) < 1.5;
	let viewFromBelow = twSelect( camH < 0.0, ! twIn.front, nearSurface && ! folded );
#else
	let viewFromBelow = false;
#endif
	let seenFromBelow = twSelect( 0.0, 1.0, viewFromBelow );
	// shading normal on the viewer's side of the interface. Triangle winding can't be trusted
	// (tiny self-intersections of the choppy FFT surface render as back faces seen from above),
	// so pick the side from the camera and bend facets that face away to grazing instead of
	// flipping them (a flipped normal turns a fold into a white sky-mirror patch).
	let Nup = normalize( lerp( surf.normal, float3( 0.0, 1.0, 0.0 ), whaleW.y * 0.75 ) + float3( ninjaWake.x, 0.0, ninjaWake.y ) );
	let Nside = twSelect( Nup, - Nup, viewFromBelow );
	let Nview = normalize( Nside + V * max( - dot( Nside, V ) + 0.03, 0.0 ) );
#if TW_FROZEN
	// before the medium split: its samples need uniform control flow (mat.frozen is per draw)
	TwSlush ice = {};
#if TW_FROZEN == 2
	// lean frozen variant: drawn only while frozen, the water shading below compiles out
	let frozenOn = true;
#else
	let frozenOn = mat.frozen > 0.0;
#endif
	if ( frozenOn ) { ice = twSlush( lagXZ, footprint ); }
#endif

	// roughness from unresolved slope variance (Cox-Munk: mss = 0.003 + 0.00512 U)
	let mss = ( 0.003 + frame.windSpeed * 0.00512 ) * waterSurface.slopeScale;
	let kpx = PI / footprint;
	let unresolved = sat( log2( 110.0 / kpx ) / 9.0 );
	let roughVar = surf.rough * surf.rough;
	let alpha2 = ( mat.waterRoughness * mat.waterRoughness + mss * 2.0 * unresolved * roughVar + foam * 0.2 + surf.aeration * 0.03 ) * ( 1.0 - whaleW.y * 0.6 );
	// slope spread the mesh / normal maps can't show at this distance (for the reflection)
	let sigmaUnres = sqrt( mss * unresolved * roughVar );

	var outCol = (float3)(0.0);
	// the share of outCol that is not the map seen through the water (djkWaterGrade)
	var ownLight = 1.0;
	var mapLight = (float3)(0.0);

	if ( ! viewFromBelow ) {

#if TW_FROZEN
		// the slush covers the whole sea: none of the water's shading below shows (its glint
		// included: the slush and the floes have their own)
		if ( frozenOn ) {
			outCol = twIceShade( ice, twFloes( ice.q, footprint, L ), footprint, Nview, V, L, keyShadow );
		} else {
#endif
#if TW_SHOREBREAK
		float surfWeight=max(frame.shoreFullSea,1.-shore.y);
#else
		float surfWeight=0.;
#endif
		if (surfWeight<1.) {
		// ================= ABOVE WATER =================
		// near the leading edge the surface bends down to meet the sand like a rounded bead
		// (meniscus), tilting the normal toward dry land
		let edgeW = max( ( 1.0 - smoothstep( 0.0, 0.006, thickness ) ) * uprush, lipW );
		let nr = (float4)(0.0);
		let uphill = normalize( - float2( nr.x, nr.y ) + float2( 1e-5, 0.0 ) );
		let N = normalize( Nview + float3( uphill.x, 0.0, uphill.y ) * ( edgeW * edgeW * 0.7 ) );
		let NdV = max( dot( N, V ), 1e-4 );
		let F = fresnelDielectric( NdV, 1.333 );

		// ---- reflection
		let Rraw = reflect( - V, N );
		// unresolved facets tilt the average reflection toward the higher, darker sky: rough
		// patches (gusts) darken toward the horizon, slicks stay bright and mirror-like
		let Rup = max( Rraw.y, 0.004 ) + sigmaUnres * 1.3 * ( 1.0 - max( Rraw.y, 0.0 ) );
		let R = normalize( float3( Rraw.x, Rup, Rraw.z ) );
		// reflections pointing below the horizon hit other waves: fade toward a dark sea color
		var skyRefl = (float3)(0.0);
		var reflCol = (float3)(0.0);
		// the water's blend weight with the reflection (Ponlai: the mean Fresnel over the visible facets)
		var reflWeight = F;
		if ( ( ponlaiBits & PONLAI_REFLECTION ) != 0 ) {
			// Water.ts reflection: the mean surface's lobe over the slopes the pixel does not resolve
			// (their variance along the view, one axis: half of Cox and Munk's mean square slope)
			let cosMean = max( V.y, 1e-4 );
			let lobe = ponlaiReflectionLobe( 0.5 * mss * unresolved * roughVar, cosMean );
			let lobeUp = min( Rraw.y + lobe.lift, 1.0 );
			let skyShare = max( ponlaiNormalCdf( lobeUp / lobe.rise ), smoothstep( 0.25, 0.06, thickness ) );
			let skyY = max( lobeUp, 0.004 );
			let skyAcross = normalize( Rraw.xz + float2( 1e-5, 0.0 ) ) * sqrt( 1.0 - skyY * skyY );
			let skyDir = float3( skyAcross.x, skyY, skyAcross.y );
			if ( skyShare > 1e-3 ) { skyRefl = ponlaiSkyAt( skyDir, min( lobe.lobeW, skyY ) ); }
			// the band at the mirror's own elevation, what the flat sea here reflects
			let horizon = ponlaiSkyAt( normalize( float3( Rraw.x, V.y, Rraw.z ) + float3( 1e-5, 0.0, 0.0 ) ), PONLAI_HORIZON_WIDTH );
			let bandRamp = smoothstep( 0.0, PONLAI_BAND_RAMP, V.y );
			reflCol = lerp( horizon * PONLAI_BELOW_HORIZON, skyRefl, skyShare ) * ( ( frame.ponlaiSea.y - 1.0 ) * bandRamp + 1.0 );
			reflWeight = F * ( lobe.facetFresnel / fresnelDielectric( cosMean, PONLAI_IOR ) ) * lobe.lobeShadow;
		} else {
			let horizonOcc = max( smoothstep( -0.12, 0.08, Rraw.y ), smoothstep( 0.25, 0.06, thickness ) );
			// (unused where both its weights are 0: horizonOcc here, the rim at the swash front below)
			if ( horizonOcc > 0.0 || frontD < 0.1 ) { skyRefl = skyReflectionRadiance( R ); }
			reflCol = lerp( twHorizonColor() * 0.35, skyRefl, horizonOcc );
		}

		// objects (pier, boat, hills, village) reflected from the screen; only rays close to the
		// horizon can hit anything, so steep reflections skip the march entirely
		// (looking down, F is tiny: the reflection can't be seen, skip the march)
#if TW_SSR
#if TW_SSR_MIRROR
		if ( twDjkClip.reflection.y > 3.5 ) {
			let seen = _djkPoolCubemap( pos, Rraw ) * mat.ssr;
			reflCol = reflCol * ( 1.0 - seen.a ) + seen.rgb;
		} else if ( twDjkClip.reflection.y > 2.5 ) {
			reflCol = lerp( reflCol, _djkMapEnvironment( Rraw ), mat.ssr );
		} else if ( twDjkClip.reflection.y > 1.5 ) {
			if ( twDjkClip.reflection.x >= 0.0 ) {
				reflCol = lerp( reflCol, _djkPlanar( pos, Rraw, screenUV, reflCol ), mat.ssr );
			}
		} else if ( twDjkClip.reflection.y > 0.5 && Rraw.y < 0.45 && F > 0.05 && mat.ssr > 0.0 ) {
			let r = _djkTopMirror( pos, Rraw, screenUV );
			reflCol = lerp( reflCol, r.rgb, r.a * mat.ssr );
		}
#endif
#if TW_SSR_MARCH
#if TW_SSR_MIRROR
		if ( twDjkClip.reflection.y < 0.5 && Rraw.y < 0.45 && F > 0.05 && mat.ssr > 0.0 ) {
#else
		if ( Rraw.y < 0.45 && F > 0.05 && mat.ssr > 0.0 ) {
#endif
			let Rv = normalize( ( mul( float4( Rraw, 0.0 ), frame.view ) ).xyz );
			// (rays toward the camera get no weight: see facing in _waterSSR)
			if ( Rv.z < 0.5 ) {
				let r = _waterSSR( posV, Rv, pos.y, Rraw.y );
				reflCol = lerp( reflCol, r.rgb, r.a * mat.ssr );
			}
		}
#endif
#endif


		// DinurdoJK: 1, or 0 with r_waterReflections off (the sky included; the sun's glints stay).
		reflWeight *= mat.reflectionStrength;
		skyRefl *= mat.reflectionStrength;

		// ---- sun specular (GGX), sun light already includes shadowing
		let H = normalize( L + V );
		let NdL = max( dot( N, L ), 0.0 );
		let NdH = max( dot( N, H ), 0.0 );
		let VdH = max( dot( V, H ), 0.0 );
		let Fs = fresnelDielectric( VdH, 1.333 );
		var sunSpec = (float3)(0.0);
		if ( ( ponlaiBits & PONLAI_GLINT ) != 0 ) {
			// Water.ts key specular: Beckmann's distribution with its own Smith shadowing under the sun,
			// GGX's visibility and a soft ceiling under the moon (the moon's alpha: MOON_UNRESOLVED)
			// (Beckmann's alpha^2 is the mean square slope over both axes itself)
			let a2 = ( mat.waterRoughness * mat.waterRoughness + mss * unresolved * roughVar * lerp( 2.0 * PONLAI_MOON_UNRESOLVED, 1.0, keyChroma )
				+ foam * 0.2 + surf.aeration * 0.03 ) * ( 1.0 - whaleW.y * 0.6 );
			let sB = sqrt( a2 * 0.5 );
			let vB = ponlaiSmithG1( NdL, sB ) * ponlaiSmithG1( NdV, sB ) / max( NdL * NdV * 4.0, 1e-5 );
			let spec = ponlaiDGaussian( NdH, a2 ) * lerp( ponlaiVSmithGGX( NdL, NdV, a2 ), vB, keyChroma ) * Fs * NdL;
			let glintLight = lerp( (float3)( ponlaiLum( sunLight ) ), sunLight, keyChroma );
			let glint = min( spec, 400.0 );
			let knee = lerp( PONLAI_MOON_KNEE, 0.0, keyChroma );
			sunSpec = glintLight * ( glint / ( glint * knee + 1.0 ) );
		} else {
			let spec = _waterDGGX( NdH, alpha2 ) * _waterVSmithGGX( NdL, NdV, alpha2 ) * Fs * NdL;
			// physically the glint is ~1e5x brighter than the sky; clamp to stay inside fp16 range
			sunSpec = sunLight * min( spec, 400.0 );
		}

		// ---- refraction / water volume
		// Trace the refracted view ray (Snell) to the sea floor instead of using the straight
		// screen ray: at grazing angles the straight ray overestimates the water path ~10x.
		// view ray inside the water (unit, downward). Facets of a curling crest can refract it
		// upward on a coarse mesh; keep it heading down into the water body.
		let Tr = refract( - V, N, 1.0 / 1.333 );
		let Tv = normalize( float3( Tr.x, min( Tr.y, -0.08 ), Tr.z ) );
		let tDown = max( - Tv.y, 0.04 );
		let surfViewZ = posV.z;

#if TW_SEABED
		// water column below the surface along the refracted ray (terrain, 2 refinements)
		// DinurdoJK: upstream's terrain variant with the seabed from the depth copy (_djkSeabedHeightAt).
		// Without it the end point sat 80 m down everywhere: far across the screen from the pixel, off the
		// bottom edge (an arc where it fell back to the unrefracted pixel) and onto the player above the
		// water. No bed behind the pixel (open ocean): 400 m, as upstream without terrain.
		// (the bed straight behind the pixel: any point on its view ray past the surface)
		// (r_tidewaterAB 4: pool clip params.y turns the trace off, the fixed 400 m column as upstream without terrain)
		var bedH = -1e4;
		if ( twDjkClip.params.y < 0.5 ) { bedH = _djkSeabedHeightAt( pos - V, surfViewZ, -1e4 ); }
		let L0 = max( pos.y - bedH, 0.0 ) / tDown;
		// deep water: the end point is capped at 80 m and the column is opaque long before, so the
		// refinements can't change the result
		var Lt = L0;
		if ( L0 < 100.0 ) {
			let L1 = max( pos.y - _djkSeabedHeightAt( pos + Tv * min( L0, 200.0 ), surfViewZ, bedH ), 0.0 ) / tDown;
			Lt = max( pos.y - _djkSeabedHeightAt( pos + Tv * min( L1 * 0.5 + L0 * 0.5, 200.0 ), surfViewZ, bedH ), 0.0 ) / tDown;
		}
		let Lter = clamp( Lt, 0.0, 400.0 );

		// project the refracted end point to the screen
		let pEnd = pos + Tv * min( Lter, 80.0 );
		let clipEnd = mul( ( mul( float4( pEnd, 1.0 ), frame.view ) ), frame.proj );
		let ndcEnd = clipEnd.xy / max( clipEnd.w, 1e-4 );
		let uvR = float2( ndcEnd.x * 0.5 + 0.5, ndcEnd.y * -0.5 + 0.5 );
		let onScreen = all( uvR > (float2)(0.0) ) && all( uvR < (float2)(1.0) );
		var uvF = screenUV;
		var dR = 0.0;
		var sceneCol = (float3)(0.0);
		// nothing under the water there (shallows above the clip height, off screen): the opaque copy,
		// where the refracted sample lies behind the water surface, else the unrefracted pixel
		let dO = _waterSceneDepthAt( uvR );
		let valid = onScreen && ! isSky( dO ) && surfViewZ + viewDepth( dO ) > WATER_BEHIND;
		uvF = twSelect( screenUV, uvR, valid );
		dR = twSelect( _waterSceneDepthAt( screenUV ), dO, valid );
		sceneCol = waterSceneColor.SampleLevel( smpLinearClamp, uvF, 0.0 ).rgb;

		// Objects in front of the sea floor (pylons, rocks, reef) shorten the path.
		// DinurdoJK: zero opaque depth means no geometry. Reconstructing it with
		// the host's finite projection creates a fictitious surface at the far
		// plane and a bright band where the open sea crosses that plane.
		var pathLen = Lter;
		if ( ! isSky( dR ) ) {
			let hitDepth = viewDepth( dR );
			// The unrefracted fallback may also contain an object in front of
			// the water. Keep genuine shallow hits; reject only foreground hits.
			if ( surfViewZ + hitDepth > 0.0 ) {
				let qView = viewPositionFromViewZ( uvF, - hitDepth );
				let qDist = length( qView - posV );
				pathLen = min( pathLen, qDist );
			}
		}
		pathLen = clamp( pathLen, 0.0, 400.0 );
#else
		let sceneCol = (float3)(0.0);
		let pathLen = 400.0;
#endif

		// bubbles mixed into the water (the surf behind breakers, wakes): a strong scatterer, the water
		// turns milky turquoise and the bottom disappears (WaterSurface.fragment aeration)
		let aer = surf.aeration;
		// sand stirred up where the bores have just passed (the foam they left marks that water):
		// clouds of sediment, not a uniform tint
		let sandK = 1.0;
		let sigA = frame.waterAbsorption;
		let sigS = frame.waterScattering + aer * 1.6;
		let sigT = sigA + sigS;

		// refracted sun direction
		let Ls = - refract( - L, float3( 0.0, 1.0, 0.0 ), 1.0 / 1.333 ); // toward the sun from underwater
		let muS = max( Ls.y, 0.1 );
		let muV = max( - Tv.y, 0.15 );

		let Tview = exp( - sigT * pathLen );

		// in-scattered light along the view ray (single scattering sun + ambient), analytic
		// light at depth z: E0 * exp(-sigT * z / mu). Along the view ray z = s * muV.
		let sunIn = sunLight * ( 1.0 - fresnelDielectric( max( L.y, 0.02 ), 1.333 ) );
		let kSun = sigT * ( 1.0 + muV / muS );
		let kAmb = sigT * ( 1.0 + muV / 0.75 );
		let cosPh = dot( Tv, Ls );
		let phase = waterPhaseHG( cosPh, 0.86 ) * 0.7 + 0.02387324;
		let bb = sigS * lerp( mat.backscatter, 0.06, sat( aer * 2.0 ) );
		// multiple-scattering boosted backscatter (Gordon R = 0.33 bb/(a+bb))
		let albedoMS = bb * ( 0.33 * 4.0 ) / ( sigA + bb );
		let inSun = sunIn * ( sigS * phase + albedoMS * sigT * INV_PI ) * ( 1.0 - exp( - kSun * pathLen ) ) / kSun;
		let inAmb = twSkyIrradiance() * ( sigS * 0.25 + albedoMS * sigT ) * ( 1.0 - exp( - kAmb * pathLen ) ) / kAmb;

		// crest translucency (sun shining through thin wave tips)
		let vH = normalize( float2( V.x, V.z ) );
		let lH = normalize( float2( L.x, L.z ) + 1e-5 );
		// (light entering the top and back of a thin crest scatters out of the face over a broad lobe:
		// side-lit waves glow green too, not only when looking straight into the sun)
		let back = pow( sat( dot( vH, - lH ) * 0.6 + 0.4 ), 2.5 );
		let crest = sat( vHeight * 0.9 + 0.1 ) * ( sat( ( 1.0 - N.y ) * 4.0 ) + 0.25 );
		let sssCol = mat.crestColor * 0.06;
		let sss = sunLight * sssCol * back * crest * mat.sss * smoothstep( 0.0, 0.25, L.y );

		// the bead of the meniscus shades the sand right under it
		let bedSeen = sceneCol * Tview * ( 1.0 - 0.3 * lipW );
		let transmitted = bedSeen + inSun + inAmb + sss;

		// ---- foam
		// foam: bright diffuse scatterer (albedo ~0.85), wrapped sun + sky irradiance (skyIrradiance = E/PI)
		let foamLit = ( sunLight * ( max( dot( N, L ), 0.0 ) * 0.75 + 0.25 ) * INV_PI + twSkyIrradiance() * 0.95 ) * 0.85;
		// DinurdoJK: actor wake foam keeps only a quarter of the sun/sky tint, as the lake and Coast
		let foamGrey = 0.5 * ( dot( foamLit, float3( 0.2126, 0.7152, 0.0722 ) ) + max( foamLit.r, max( foamLit.g, foamLit.b ) ) );
		let foamCol = lerp( foamLit, (float3)( foamGrey ), 0.75 * sat( ninjaWake.z ) ) * mat.foamIntensity;

		// a thin bright rim just behind the edge: the rounded bead catches the sky
		let rim = smoothstep( 0.0, 0.025, frontD ) * smoothstep( 0.1, 0.035, frontD ) * uprush;
		let water = lerp( transmitted, reflCol, reflWeight ) + sunSpec + skyRefl * ( 0.22 * rim );
		let shaded = lerp( water, foamCol + sunSpec * 0.05, sat( foam ) );
		// fade into the sand right at the leading edge (anti-aliased by the film thickness)
		let edgeAA = smoothstep( 0.0, max( fwidth( thickness ) * 1.5, 0.004 ), thickness );
		// contact shadow: the sand just ahead of the advancing edge is darkened (the bead's
		// shadow and the wetting front), fading within ~15 cm
		outCol = shaded;
		let bedShare = ( 1.0 - sat( reflWeight ) ) * ( 1.0 - sat( foam ) );
		ownLight = 1.0 - dot( Tview, (float3)( 1.0 / 3.0 ) ) * bedShare;
		mapLight = bedSeen * bedShare;
		if ( edgeAA < 1.0 ) {
			let contact = smoothstep( -0.16, -0.005, frontD ) * ( 1.0 - edgeAA ) * uprush;
			let sandC = waterSceneColor.SampleLevel( smpLinearClamp, screenUV, 0.0 ).rgb * ( 1.0 - 0.3 * contact );
			outCol = lerp( sandC, shaded, edgeAA );
			ownLight *= edgeAA;
			mapLight = lerp( sandC, mapLight, edgeAA );
		}
		}
#if TW_SHOREBREAK
		if(surfWeight>0.) {
			float4 shoreFoam=simState;
			shoreFoam.xy=max(shoreFoam.xy,float2(foam,foam)*shore.y);
			float3 sbCol=shoreBreakSurface(float3(pos.x,vHeight,pos.z),Nview,V,twIn.pixel,flowUV,turb,
				shoreFoam,crestGeom,swash,max(0.,vHeight-shore.w),shore.z,clear,shoreZ,
				float2(1.,1.)*(mss*unresolved*roughVar*shore.y),shore.y,keyShadow,crestFoam,edgeCoverage,bankDir,section,sunPath);
			outCol=lerp(outCol,sbCol,surfWeight);
			// (the surf's own optics: about a metre of it hides the sand)
			float sbOwn=edgeCoverage*max(saturate(shoreFoam.x),1.-exp(-2.*max(0.,vHeight-shore.w)));
			ownLight=lerp(ownLight,sbOwn,surfWeight);
			mapLight=lerp(mapLight,sbCol*(1.-sbOwn),surfWeight);
		}
#endif
#if TW_FROZEN
		}
#endif
		// the haze over the sea (r_tidewaterPonlaiHaze), from the camera's height over the sea: upstream's
		// medium lies on its sea (Ponlai y = 0), the fog layer's ground with it
		if ( ( ponlaiBits & PONLAI_HAZE ) != 0 && twPonlaiHazeParams.flags.x > 0.5 ) {
			outCol = ponlaiSeaHaze( outCol, - V, dist, frame.cameraPos.y );
		}
		outCol = djkWaterGrade( outCol, min( mapLight, outCol ), ownLight, smpLinearClamp );

	} else {

		// ================= BELOW WATER (looking up at the surface) =================
#if TW_FROZEN
		if ( frozenOn ) {
			// The cover is a diffuser passing the light above it (twIceThrough). The underwater
			// composite dims everything below the surface by twIceLight, which is the water's light,
			// not the cover's own: divide it out here.
			let through = twIceThrough( ice, twFloes( ice.q, footprint, L ) );
			let ceiling = ( sunLight * ( max( L.y, 0.0 ) * INV_PI ) + twSkyIrradiance() ) * through;
			outCol = ceiling / twIceLight( mat.frozen );
		} else {
#endif
		let N = Nview;
		let NdV = max( dot( N, V ), 1e-4 );
		// from water (n=1.333) into air: eta = 1/1.333
		let F = fresnelDielectric( NdV, 0.75018755 );
		let Tt = refract( - V, N, 1.333 );
		let tValid = dot( Tt, Tt ) > 0.5;
		let Td = normalize( twSelect( float3( 0.0, 1.0, 0.0 ), Tt, tValid ) );
		// sky through Snell's window; the sun disk is bounded so grazing refractions of it far
		// away cannot bloom through the fog
		let skyT = min( skyRadianceWithClouds( Td, true ), (float3)(60.0) );

		// total internal reflection mirrors the lit water body below: the radiance of an
		// infinitely long view ray through the medium in the reflected direction
		let sigA = frame.waterAbsorption; let sigS = frame.waterScattering; let sigT = sigA + sigS;
		let bb = sigS * mat.backscatter;
		let albedoMS = bb * ( 0.33 * 4.0 ) / ( sigA + bb );
		let Rr = reflect( - V, N );
		let LsU = - refract( - L, float3( 0.0, 1.0, 0.0 ), 1.0 / 1.333 );
		let muU = max( LsU.y, 0.15 );
		let phR = waterPhaseHG( dot( Rr, LsU ), 0.86 ) * 0.7 + 0.02387324;
		let kS = sigT * ( 1.0 - min( Rr.y, 0.0 ) / muU );
		let kA = sigT * ( 1.0 - min( Rr.y, 0.0 ) / 0.8 );
		let eSunU = sunLight * ( 1.0 - fresnelDielectric( max( L.y, 0.02 ), 1.333 ) );
		let deepSun = eSunU * ( sigS * phR + albedoMS * sigT * INV_PI ) / kS;
		let deepAmb = twSkyIrradiance() * PI * ( sigS * ( 1.0 / ( 4.0 * PI ) ) + albedoMS * sigT * INV_PI ) / kA;
		var deepCol = deepSun + deepAmb;
		if ( twDjkClip.wake.z > 0.5 && twDjkClip.reflection.y > 2.5 && twDjkClip.reflection.y < 3.5 ) {
			deepCol = lerp( deepCol, _djkMapEnvironment( Rr ), mat.ssr );
		} else if ( twDjkClip.wake.z > 0.5 && F > 0.02 ) {
			var mirrorD = 0.0;
			let mirror = _djkUnderMirror( pos, Rr, screenUV, mirrorD );
			// the same light as above, only as far as what is mirrored, and that through as much water
			let toHit = mirror.rgb * exp( - sigT * mirrorD )
				+ deepSun * ( 1.0 - exp( - kS * mirrorD ) ) + deepAmb * ( 1.0 - exp( - kA * mirrorD ) );
			deepCol = lerp( deepCol, toHit, mirror.a * mat.ssr );
		}

		// objects above the water seen through Snell's window (from the viewport)
		var objUV = screenUV;
		var sceneDepthC = _waterSceneDepthAt( screenUV );
		// DinurdoJK: the waves bend them as the lakes' do (lake.slang
		// source_water_beneath): shifted by the slope, unless something under water is seen there.
		// 0.3 is about the real bend of water into air; the lakes use the whole slope of much calmer water.
		let tilt = ( mul( float4( Nup - float3( 0.0, 1.0, 0.0 ), 0.0 ), frame.view ) ).xy * 0.3;
		let shift = float2( tilt.x, - tilt.y ) / ( 1.0 + length( tilt ) * 5.0 );
		let at = clamp( screenUV + shift, (float2)(0.0005), (float2)(0.9995) );
		let d = _waterSceneDepthAt( at );
		if ( isSky( d ) || ( posV.z + viewDepth( d ) > 0.0 && worldFromDepth( at, d ).y > pos.y ) ) {
			objUV = at;
			sceneDepthC = d;
		}
		let sceneZ = - viewDepth( sceneDepthC );
		let hasObj = posV.z - sceneZ > 0.0 && sceneZ > - frame.twFar * 0.9;
		let objCol = waterSceneColor.SampleLevel( smpLinearClamp, objUV, 0.0 ).rgb;
		let transmittedU = twSelect( skyT, objCol, hasObj );

		let foamUnder = ( twSkyIrradiance() + sunLight * 0.5 ) * 0.25;
		outCol = lerp( transmittedU * ( 1.0 - F ) + deepCol * F, foamUnder, sat( foam ) * 0.7 );
#if TW_FROZEN
		}
#endif

	}

	let res = min( outCol, (float3)(16000.0) );
	r.color = float4( res, 1.0 );
	// camera velocity for TAA (default: static), plus the water mask (SceneRenderer) for the
	// underwater pass: whether the visible surface is seen from below
	r.mask = float4( seenFromBelow, 1.0, 0.0, 1.0 );

}

[shader("vertex")] VSOut vs( VertexIn i ) {
	VertexData v = {};
	v.position = i.position;
	v.normal = float3( 0.0, 1.0, 0.0 );
	v.uv = (float2)(0.0);
	v.color = (float4)(1.0);
	v.nodeData = i.nodeData;
	v.instance = i.instance;
	v.vertex = i.vertex;
	v.model = draw.model;
	v.prevModel = draw.prevModel;
	v.worldOffset = (float3)(0.0);
	v.prevWorldOffset = (float3)(1e30);
	v.useWorld = false;
	v.prevWorldPos = (float3)(1e30);
	VSOut o = {};
	materialVertex( v, o );
	float3 wp = {};
	float3 wn = {};
	float3 pwp = {};
	if ( v.useWorld ) {
		wp = v.worldPos;
		wn = v.worldNormal;
		pwp = twSelect( v.prevWorldPos, wp, v.prevWorldPos.x > 1e29 );
	} else {
		let lp = float4( v.position, 1.0 );
		wp = ( mul( lp, v.model ) ).xyz + v.worldOffset;
		wn = mul( v.normal, cofactor3( v.model ) );
		pwp = ( mul( lp, v.prevModel ) ).xyz + twSelect( v.prevWorldOffset, v.worldOffset, v.prevWorldOffset.x > 1e29 );
	}
	o.worldPos = wp;
	o.normal = wn;
	o.uv = v.uv;
	o.color = v.color;
	o.clip = mul( float4( wp, 1.0 ), frame.viewProj );
	// DinurdoJK: open sea to the horizon (pool clip off) continues past the scene's finite far clip.
	// Reserve a tiny positive *clip-space* Z, not a constant NDC Z. Beyond the
	// finite projection this gives depth = floorZ / W, so farther water still
	// loses the reversed-Z depth test to nearer water (including mask/wire draws).
	// Keep the normal host depth almost all the way to its far plane; using a
	// full infinite projection here would change occlusion against ordinary BSP.
	if ( twDjkClip.params.z > 0.5 && o.clip.w > 0.0 ) {
		let floorZ = frame.twNear * TW_HORIZON_CLIP_Z_SCALE;
		o.clip.z = max( o.clip.z, floorZ );
	}
	o.curClip = mul( float4( wp, 1.0 ), frame.viewProjNoJitter );
	o.prevClip = mul( float4( pwp, 1.0 ), frame.prevViewProjNoJitter );
	return o;
}


FragInput fragInput( VSOut vs, bool front ) {
	FragInput twIn = {};
	twIn.vs = vs;
	twIn.P = vs.worldPos;
	var N = normalize( vs.normal );
	N = twSelect( -N, N, front );
	twIn.N = N;
	twIn.V = normalize( frame.cameraPos - vs.worldPos );
	twIn.uv = vs.uv;
	twIn.color = vs.color;
	twIn.front = front;
	twIn.pixel = vs.clip.xy;
	return twIn;
}

Surface surfaceOf( FragInput twIn ) {
	var s = defaultSurface( twIn.N );
	s.albedo = mat.color * twIn.color.rgb;
	s.alpha = mat.opacity * twIn.color.a;
	s.roughness = mat.roughness;
	s.metalness = mat.metalness;
	s.emissive = mat.emissive;
	materialSurface( twIn, s );
	return s;
}


// DinurdoJK draws the water into its single-colour ocean pass: velocity and the water mask
// (Tidewater's scene.velocity / scene.waterMask targets) have no consumer there.
struct FragOut {
	[[vk::location(0)]] float4 color : SV_Target0;
};

[shader("fragment")] FragOut fs( VSOut vs, bool front : SV_IsFrontFace ) {
#if TW_ROOM_LIGHT
	twRoomAt( vs.worldPos );
#endif
	let twIn = fragInput( vs, front );
	var s = surfaceOf( twIn );
	s.normal = normalize( s.normal );
	s.clearcoatNormal = normalize( s.clearcoatNormal );
	FragResult r = {};
	r.color = float4( s.albedo + s.emissive, s.alpha );
	let cur = vs.curClip.xy / vs.curClip.w;
	let prev = vs.prevClip.xy / vs.prevClip.w;
	r.velocity = float4( ( cur - prev ) * float2( 0.5, -0.5 ), 0.0, 1.0 );
	r.mask = (float4)(0.0);
	materialOutput( twIn, s, r );
	FragOut twOut = {};
	twOut.color = r.color;
	// premultiplied: opaque outputs overwrite, blended ones weight their motion by coverage
	let a = twSelect( 1.0, r.color.a, false ) * 1.0;
	// DinurdoJK: promoted pools that are not open sea keep to their footprint.
#if TW_POOL_CLIP
	if ( twDjkClipped( vs.worldPos ) ) { discard; }
#endif
	return twOut;
}

// ShoreBreak WaterSurface.FRAG_BACK, depth-only in the host projection.
[shader("fragment")] void fs_back(VSOut vs) {
	if (twDjkClipped(vs.worldPos)) discard;
	let coast=shoreAt(vs.worldPos.xz);
	if (vs.worldPos.y-frame.seaLevel-coast.w<.0012) discard;
}

// DinurdoJK: Tidewater's scene.waterMask target as its own pass (the host ocean pass has a
// single colour target). Redrawn over the water's own depth (GreaterEqual, no write); the
// classification is materialOutput's, with the jacobian of waterSurfaceFragment.
[shader("fragment")] float4 fs_mask( VSOut vs, bool front : SV_IsFrontFace ) : SV_Target0 {
	let lagXZ = vs.vLagXZ;
	let depth = vs.vSeaDepth;
	let rough = seaDetailSample( lagXZ ).rough;
	var d = (float4)(0.0);
#if TW_SAILING
	let sailDx = ddx( lagXZ );
	let sailDy = ddy( lagXZ );
	if ( oceanSailing() ) {
		d += sailingDerivativesGrad( oceanDerivatives, smpAniso4Repeat, lagXZ, 0, sailDx, sailDy );
		d += sailingDerivativesGrad( oceanDerivatives, smpAniso4Repeat, lagXZ, 1, sailDx, sailDy );
	} else
#endif
	{
		d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 0 ].x, float(0)) ) * ( waterSurfaceCascadeAttenuation( 0, depth ) );
		d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 1 ].x, float(1)) ) * ( waterSurfaceCascadeAttenuation( 1, depth ) * lerp( 1.0, rough, 0.4 ) );
	}
	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 2 ].x, float(2)) ) * ( waterSurfaceCascadeAttenuation( 2, depth ) * rough );
	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 3 ].x, float(3)) ) * ( waterSurfaceCascadeAttenuation( 3, depth ) * rough );
	d *= waterSurface.amplitude;
	let jac = ( d.z + 1.0 ) * ( d.w + 1.0 );
	let camH = frame.cameraPos.y - waterQueryCameraState().x;
	let folded = jac < 0.1;
	let nearSurface = abs( camH ) < 1.5;
	let viewFromBelow = twSelect( camH < 0.0, ! front, nearSurface && ! folded );
	if ( twDjkClipped( vs.worldPos ) ) { discard; }
	let coast = shoreAt(vs.worldPos.xz);
	if (coast.y < 1. && coast.w >= 0. && uSweView.SampleLevel(smpLinearClamp,sweUV(vs.worldPos.xz),0).x < .0001) { discard; }
	return float4( twSelect( 0.0, 1.0, viewFromBelow ), 1.0, 0.0, 1.0 );
}

// DinurdoJK: r_showtris ocean wireframe (PolygonMode::Line), the colour of the other native oceans'.
[shader("fragment")] float4 fs_wire( VSOut vs ) : SV_Target0 {
	if ( twDjkClipped( vs.worldPos ) ) { discard; }
	return float4( 0.0, 0.9, 1.0, 1.0 );
}
