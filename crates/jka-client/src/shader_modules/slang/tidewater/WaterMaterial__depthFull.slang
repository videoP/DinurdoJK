// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
#include "djk_shared/tw_client_interface.slang"
#ifndef TW_WHALE_WATER
#define TW_WHALE_WATER 0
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
	float streakAmount;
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
	float _pad;
	float3 crestColor;
	float _padCrest;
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
#include "djk_shared/tw_client_djk_water.slang"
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
			break;
		}
	}

	var color = (float3)(0.0);
	var weight = 0.0;
	if ( hit ) {
		// refine between the last miss and the hit
		var a = prevT; var b = t;
		for ( var k = 0; k < 3; k++ ) {
			let m = ( a + b ) * 0.5;
			let p = posV + Rv * m;
			let behind = p.z < _waterSceneZAt( _waterProject( p ) );
			b = twSelect( b, m, behind );
			a = twSelect( m, a, behind );
		}
		let hitT = b;
		let hitV = posV + Rv * b;
		let uv = _waterProject( hitV );
		// after refining, the ray must really touch the surface there (a ray that only passed far
		// behind a thin or distant object is a false hit)
		let gap = abs( _waterSceneZAt( uv ) - hitV.z );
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

// ---- cdlod

struct CdlodVertex { float2 worldXZ; float spacing; float morphK; float lod; float size;};

// Morph in world space on the LOD's own vertex lattice (spacing h). Quarter nodes of a
// partially subdivided parent carry the parent's LOD, so their extra vertices first snap
// onto that lattice; every node covering a point then computes the same position.
float2 cdlodSnapped( float4 node, float2 grid ) {
	let h = cdlod.morph[ int( node.w ) ].z;
	let p = node.xy + grid * node.z;
	return floor( p / h + 1e-3 ) * h;
}

CdlodVertex cdlodMorph( float4 node, float2 grid, float3 viewPos, float y0 ) {
	let lod = int( node.w );
	let m = cdlod.morph[ lod ];
	let h = m.z;
	let p = node.xy + grid * node.z;
	let idx = floor( p / h + 1e-3 );
	let snapped = idx * h;
	let dist = length( viewPos - float3( snapped.x, y0, snapped.y ) );
	let morphK = clamp( ( dist - m.x ) * m.y, 0.0, 1.0 );
	let odd = frac( idx * 0.5 ) * 2.0;
	CdlodVertex o = {};
	o.worldXZ = snapped - odd * h * morphK;
	o.spacing = h * ( morphK + 1.0 );
	o.morphK = morphK;
	o.lod = node.w;
	o.size = node.z;
	return o;
}

#include "djk_shared/tw_surface_attenuation_7ea8f757.slang"

#include "djk_shared/tw_seaDetail_9ab15d07.slang"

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
		let level = max( log2( spacing / 2.863281 ) + 0.7, 0.0 );
		let att = waterSurfaceCascadeAttenuation( 0, depth );
		let uv = worldXZ / ocean.sizes[ 0 ].x;
		let s = oceanDisplacement.SampleLevel( smpLinearRepeat, float3(uv, float(0)), level );
		disp += s.xyz * att;
		// foam coverage is smooth enough to evaluate per vertex (sampled at a fixed detail level,
		// the displacement sample itself from there on)
		var fv = s.w;
		if ( level < 1.5 ) { fv = oceanDisplacement.SampleLevel( smpLinearRepeat, float3(uv, float(0)), 1.5 ).w; }
		foam += fv * 0.350000 * att;
	}
	{
		// band-limit to the mesh spacing to avoid aliasing / swimming
		let level = max( log2( spacing / 0.613281 ) + 0.7, 0.0 );
		let att = waterSurfaceCascadeAttenuation( 1, depth );
		let uv = worldXZ / ocean.sizes[ 1 ].x;
		let s = oceanDisplacement.SampleLevel( smpLinearRepeat, float3(uv, float(1)), level );
		disp += s.xyz * att;
		// foam coverage is smooth enough to evaluate per vertex (sampled at a fixed detail level,
		// the displacement sample itself from there on)
		var fv = s.w;
		if ( level < 1.5 ) { fv = oceanDisplacement.SampleLevel( smpLinearRepeat, float3(uv, float(1)), 1.5 ).w; }
		foam += fv * 0.450000 * att;
	}
	{
		// band-limit to the mesh spacing to avoid aliasing / swimming
		let level = max( log2( spacing / 0.130078 ) + 0.7, 0.0 );
		let att = waterSurfaceCascadeAttenuation( 2, depth );
		let uv = worldXZ / ocean.sizes[ 2 ].x;
		let s = oceanDisplacement.SampleLevel( smpLinearRepeat, float3(uv, float(2)), level );
		disp += s.xyz * att;
		// foam coverage is smooth enough to evaluate per vertex (sampled at a fixed detail level,
		// the displacement sample itself from there on)
		var fv = s.w;
		if ( level < 1.5 ) { fv = oceanDisplacement.SampleLevel( smpLinearRepeat, float3(uv, float(2)), 1.5 ).w; }
		foam += fv * 0.500000 * att;
	}
	{
		// band-limit to the mesh spacing to avoid aliasing / swimming
		let level = max( log2( spacing / 0.027734 ) + 0.7, 0.0 );
		let att = waterSurfaceCascadeAttenuation( 3, depth );
		let uv = worldXZ / ocean.sizes[ 3 ].x;
		let s = oceanDisplacement.SampleLevel( smpLinearRepeat, float3(uv, float(3)), level );
		disp += s.xyz * att;
		// foam coverage is smooth enough to evaluate per vertex (sampled at a fixed detail level,
		// the displacement sample itself from there on)
		var fv = s.w;
		if ( level < 1.5 ) { fv = oceanDisplacement.SampleLevel( smpLinearRepeat, float3(uv, float(3)), 1.5 ).w; }
		foam += fv * 0.250000 * att;
	}

	disp *= waterSurface.amplitude;

	var extra = (float3)(0.0);
	var shoreN = float3( 0.0, 1.0, 0.0 );
	var shoreFoam = 0.0;
	var swash = 0.0;
	var surfMask = (float2)(0.0); // clear plunging face, whitewater roller relief (m)



	var total = disp + extra;
	var y = frame.seaLevel + total.y;



	WaterSurfaceVertex o = {};
	o.position = float3( worldXZ.x + total.x, y, worldXZ.y + total.z );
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
	var foamSum = 0.0;
	// the clear concave face of a plunging wave overhangs the trough: the foam carried by the
	// (depth-averaged, world-space) shore simulation below it is not on the face
	let face = 0.0;
	// (some of it stays: the lace of the previous wave is drawn up the face)
	let simFoam = 0.0;
	foamSum += simFoam;
	// bubbles mixed into the water (milky, turquoise, hides the bottom): surf and wake
	var aeration = 0.0;

	// world-space gusts / slicks modulate the short wind waves (non-repeating dark and bright patches)
	let det = seaDetailSample( lagXZ );
	let rough = det.rough;

	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 0 ].x, float(0)) ) * ( waterSurfaceCascadeAttenuation( 0, depth ) );
	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 1 ].x, float(1)) ) * ( waterSurfaceCascadeAttenuation( 1, depth ) * lerp( 1.0, rough, 0.4 ) );
	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 2 ].x, float(2)) ) * ( waterSurfaceCascadeAttenuation( 2, depth ) * rough );
	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 3 ].x, float(3)) ) * ( waterSurfaceCascadeAttenuation( 3, depth ) * rough );

	d *= waterSurface.amplitude;
	var slopes = float2( d.x / max( d.z + 1.0, 0.2 ), d.y / max( d.w + 1.0, 0.2 ) );

	// Near-field capillary ripples. Within a few metres of the camera a pixel covers less than
	// the finest cascade's texel (~3 cm), so the surface looks glassy. Re-sample that cascade at
	// ~1 m and ~2.3 m tiles (rotated, so they never line up with it) wherever the footprint is
	// small. Damped in slicks with the short wind waves. Explicit LOD: this runs in a branch.
	let twNear = smoothstep( 0.04, 0.01, footprint ) * rough;
	if ( twNear > 0.002 ) {
		let c1 = oceanDerivatives.SampleLevel( smpLinearRepeat, float3(float2( lagXZ.x * 0.808028 - lagXZ.y * 0.589145, lagXZ.x * 0.589145 + lagXZ.y * 0.808028 ) * 1.028169, float(3)), max( log2( footprint / 0.003799 ), 0.0 ) );
		let c2 = oceanDerivatives.SampleLevel( smpLinearRepeat, float3(float2( lagXZ.x * -0.538961 - lagXZ.y * 0.842330, lagXZ.x * 0.842330 + lagXZ.y * -0.538961 ) * 0.436620, float(3)), max( log2( footprint / 0.008947 ), 0.0 ) );
		// gradients back into world axes (transpose of the rotation)
		let g1 = c1.xy; let g2 = c2.xy;
		let g = float2( g1.x * 0.808028 - g1.y * -0.589145, g1.x * -0.589145 + g1.y * 0.808028 ) * 0.55 + float2( g2.x * -0.538961 - g2.y * -0.842330, g2.x * -0.842330 + g2.y * -0.538961 ) * 0.35;
		slopes += g * twNear;
	}
	let jac = ( d.z + 1.0 ) * ( d.w + 1.0 );


	// base normal: large shoreline waves (per-vertex, can overhang) perturbed by FFT detail
	float3 normal = {};
	var baseNormal = float3( 0.0, 1.0, 0.0 );

	normal = normalize( float3( - slopes.x, 1.0, - slopes.y ) );

	// whitecaps: persistent (per vertex) + fresh where the surface is compressed right now;
	// more of them inside gusts, plus windrow lines in fresh wind
	let fresh = sat( ( ocean.foamBias - 0.15 - jac ) * 2.0 );
	var whitecaps = vertexFoam + fresh;
	whitecaps = whitecaps * lerp( 0.5, 1.5, det.gust ) + det.streak * 0.5;
	let coverage = sat( ( foamSum + whitecaps ) * waterSurface.foamCoverage );

	// foam pattern: an irregular bubbly mat thresholded by coverage, so foam grows, tears into
	// lace and dissolves naturally
	let fuv = lagXZ * waterSurface.foamScale;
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

	WaterSurfaceFrag o = {};


	o.normal = normal;
	o.foam = foam;
	o.coverage = coverage;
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

// ---- DinurdoJK r_tidewaterPonlaiSea: Ponlai's sea lighting (packages/render/ocean/Water.ts,
// SlopeLobe.ts) on the Tidewater surface. frame.ponlaiSea: x on, y shared.skyLift, z keyChroma.
static const float PONLAI_IOR = 1.333;
// Water.ts BELOW_HORIZON, REFLECTION_BAND.ramp, MOON_UNRESOLVED, MOON_KNEE
static const float PONLAI_BELOW_HORIZON = 0.6;
static const float PONLAI_BAND_RAMP = 0.18;
static const float PONLAI_MOON_UNRESOLVED = 0.7;
static const float PONLAI_MOON_KNEE = 1.5;
// HORIZON_MIP 5 of the 512 x 256 panorama: 32 texels of PI / 256 (a band some 20 degrees high)
static const float PONLAI_HORIZON_WIDTH = 32.0 * PI / 256.0;
static const float PONLAI_PANORAMA_TEXEL = PI / 256.0;
// SeaOptics.ts ABSORPTION, BACKSCATTER (shared.ts sigA, bb); Water.ts SURF_BUBBLES
static const float3 PONLAI_SIG_A = float3( 0.30, 0.060, 0.040 );
static const float3 PONLAI_BB = float3( 0.0022, 0.0028, 0.0046 );
static const float PONLAI_SURF_BUBBLES = 0.02 * 0.75 * 0.005 / 1e-3;
static const float PONLAI_SKY_INTO_WATER = 0.934;
static const float PONLAI_SKY_PATH = 1.2;
static const float PONLAI_RRS_MAX = 0.6 / PI;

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
// VolumetricHaze.ts sampleLight: a tricubic B-spline (eight trilinear taps) or trilinear
float4 ponlaiHazeLight( float3 uvw, float block ) {
	let size = twPonlaiHazeParams.grid.xyz;
	let trilinear = ponlaiHazeTap( uvw * size, block );
	if ( twPonlaiHazeParams.switches.y <= 0.5 ) { return trilinear; }
	let coord = uvw * size - 0.5;
	let index = floor( coord );
	let f = coord - index;
	let f2 = f * f;
	let f3 = f2 * f;
	let w0 = ( - f3 + f2 * 3.0 - f * 3.0 + 1.0 ) / 6.0;
	let w1 = ( f3 * 3.0 - f2 * 6.0 + 4.0 ) / 6.0;
	let w2 = ( f3 * -3.0 + f2 * 3.0 + f * 3.0 + 1.0 ) / 6.0;
	let w3 = f3 / 6.0;
	let g0 = w0 + w1;
	let g1 = w2 + w3;
	// (upstream's tap uvs times the size)
	let h0 = index - 0.5 + w1 / g0;
	let h1 = index + 1.5 + w3 / g1;
	let z0 = lerp( lerp( ponlaiHazeTap( float3( h1.x, h1.y, h0.z ), block ), ponlaiHazeTap( float3( h0.x, h1.y, h0.z ), block ), g0.x ),
		lerp( ponlaiHazeTap( float3( h1.x, h0.y, h0.z ), block ), ponlaiHazeTap( float3( h0.x, h0.y, h0.z ), block ), g0.x ), g0.y );
	let z1 = lerp( lerp( ponlaiHazeTap( float3( h1.x, h1.y, h1.z ), block ), ponlaiHazeTap( float3( h0.x, h1.y, h1.z ), block ), g0.x ),
		lerp( ponlaiHazeTap( float3( h1.x, h0.y, h1.z ), block ), ponlaiHazeTap( float3( h0.x, h0.y, h1.z ), block ), g0.x ), g0.y );
	return lerp( z1, z0, g0.z );
}
float3 ponlaiOpacity( float d ) {
	let tau = twPonlaiHazeParams.sigma.xyz * d;
	return ponlaiBandToDisplay( tau * ponlaiExpShare3( tau ), twPonlaiHazeParams.sigma.w );
}
// `colour` seen through the haze along the world direction `dir` over `reach` metres from a camera at
// Ponlai height `originY`: VolumetricHaze.ts `apply` with the sea's whole light (drifted, as the
// composite reads it)
float3 ponlaiSeaHaze( float3 colour, float3 dir, float reach, float originY ) {
	let P = twPonlaiHazeParams;
	let block = abs( dir.x ) > abs( dir.z ) ? ( dir.x > 0.0 ? 0.0 : 1.0 ) : ( dir.z > 0.0 ? 2.0 : 3.0 );
	let view = mul( float4( dir, 0.0 ), P.view[ uint( block ) ] ).xyz;
	let clip = mul( float4( view, 1.0 ), P.projection );
	let q = float2( clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5 );
	let forward = max( - view.z, 1e-4 );
	let at = min( reach * forward, P.grid.w );
	let uvw = float3( q, ( ponlaiSliceCoordinate( at ) - 0.5 ) / P.grid.z );
	let light = ponlaiHazeLight( uvw, block );
	let lit = light.rgb * P.layer.w * frame.envIntensity;
	let depth = reach * ponlaiMeanExtinction( originY, originY + dir.y * reach, P.layer.xyz, P.ground.xyz );
	let along = depth * light.a;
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
	let ponlaiSea = frame.ponlaiSea.x > 0.5;
	let keyChroma = frame.ponlaiSea.z;



	// water film thickness at this pixel and the distance to the swash front (ShoreWaves.swashEdge):
	// the sheet ends exactly on its analytic leading edge, not on the mesh triangles
	let groundH = -500.0;
	var thickness = 10.0;
	var frontD = 1e3;
	var swTau = 0.0;
	var swRt = 0.0;

	// the foam line riding the swash front, per pixel: a dense bubbly bead right at the edge while
	// the sheet runs up, a thinning lace behind it; weaker in the backwash (it sinks into the sand)
	let uprush = smoothstep( 0.46, 0.32, swTau );
	let bead = smoothstep( -0.01, 0.05, frontD ) * smoothstep( 0.6, 0.12, frontD );
	let trail = smoothstep( -0.01, 0.25, frontD ) * smoothstep( 2.2, 0.3, frontD );
	// patchy along the front (dense bunches and thin stretches), not an even white rope (only where
	// the edge foam below can be non-zero: it is weighted by the run-up and the shallow depth)
	var edgePatch = 1.0;

	let edgeFoam = ( bead * lerp( 0.45, 1.1, uprush ) * lerp( 0.35, 1.0, edgePatch ) + trail * lerp( 0.12, 0.4, uprush ) * edgePatch ) * smoothstep( 0.0, 1.0, swRt ) * smoothstep( 0.4, -0.2, vDepth );
	// the meniscus: the last decimetre of the advancing sheet bends down to the sand
	let lipW = ( 1.0 - smoothstep( 0.0, 0.14, frontD ) ) * uprush;

	let simState = (float4)(0.0);
	let surf = waterSurfaceFragment( lagXZ, footprint, vDepth, twIn.vs.vFoam, twIn.vs.vShoreN, twIn.vs.vShoreFoam + edgeFoam, simState.x, simState, twIn.vs.vSurfMask, pos );
	var foam = surf.foam;
	// the whale's churned white water and flat fluke-print slick (WhaleWater.js)
	#if TW_WHALE_WATER
	let whaleW = whaleWater( pos.xz );
#else
	let whaleW = (float2)(0.0);
#endif
	foam = max( foam, whaleW.x );

	// Which medium is the view ray in before it reaches this fragment? The water surface is a closed
	// interface: a front face (its air side towards the camera) is seen from the air, a back face from
	// the water. For the visible (nearest) fragment this is the medium the ray starts in at the near
	// clip plane, which is exactly how the clip plane slices the water. The winding can't be trusted
	// in folds of the choppy / breaking surface: there, and well above or below the surface, the
	// camera's own medium decides.
	let camH = frame.cameraPos.y - waterQueryCameraState().x;
	let folded = surf.jacobian < 0.1;
	let nearSurface = abs( camH ) < 1.5;
	let viewFromBelow = twSelect( camH < 0.0, ! twIn.front, nearSurface && ! folded );
	let seenFromBelow = twSelect( 0.0, 1.0, viewFromBelow );
	// shading normal on the viewer's side of the interface. Triangle winding can't be trusted
	// (tiny self-intersections of the choppy FFT surface render as back faces seen from above),
	// so pick the side from the camera and bend facets that face away to grazing instead of
	// flipping them (a flipped normal turns a fold into a white sky-mirror patch).
	let Nup = normalize( lerp( surf.normal, float3( 0.0, 1.0, 0.0 ), whaleW.y * 0.75 ) );
	let Nside = twSelect( Nup, - Nup, viewFromBelow );
	let Nview = normalize( Nside + V * max( - dot( Nside, V ) + 0.03, 0.0 ) );

	// roughness from unresolved slope variance (Cox-Munk: mss = 0.003 + 0.00512 U)
	let mss = ( 0.003 + frame.windSpeed * 0.00512 ) * waterSurface.slopeScale;
	let kpx = PI / footprint;
	let unresolved = sat( log2( 110.0 / kpx ) / 9.0 );
	let roughVar = surf.rough * surf.rough;
	let alpha2 = ( mat.waterRoughness * mat.waterRoughness + mss * 2.0 * unresolved * roughVar + foam * 0.2 + surf.aeration * 0.03 ) * ( 1.0 - whaleW.y * 0.6 );
	// slope spread the mesh / normal maps can't show at this distance (for the reflection)
	let sigmaUnres = sqrt( mss * unresolved * roughVar );

	var outCol = (float3)(0.0);
	var ssrW = 0.0;
	var dbgPath = 0.0;
	var dbgScene = (float3)(0.0);
	var dbgSrc = (float3)(0.0); // which image the seabed came from (debug view 12)
	var dbgRefr = (float3)(0.0); // refraction image at the end point: coverage, depth > 0, behind (13)

	if ( ! viewFromBelow ) {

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
		if ( ponlaiSea ) {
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
		if ( Rraw.y < 0.45 && F > 0.05 && mat.ssr > 0.5 ) {
			let Rv = normalize( ( mul( float4( Rraw, 0.0 ), frame.view ) ).xyz );
			// (rays toward the camera get no weight: see facing in _waterSSR)
			if ( Rv.z < 0.5 ) {
				let r = _waterSSR( posV, Rv, pos.y, Rraw.y );
				reflCol = lerp( reflCol, r.rgb, r.a );
				ssrW = r.a;
			}
		}


		reflCol *= mat.reflectionStrength;

		// ---- sun specular (GGX), sun light already includes shadowing
		let H = normalize( L + V );
		let NdL = max( dot( N, L ), 0.0 );
		let NdH = max( dot( N, H ), 0.0 );
		let VdH = max( dot( V, H ), 0.0 );
		let Fs = fresnelDielectric( VdH, 1.333 );
		var sunSpec = (float3)(0.0);
		if ( ponlaiSea ) {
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
		// thin breaking crests: the refracted ray leaves through the back of the wave into the sky
		let crestT = 1e4;
		let thruCrest = crestT < Lter;

		// project the refracted end point to the screen
		let pEnd = pos + Tv * min( Lter, 80.0 );
		let clipEnd = mul( ( mul( float4( pEnd, 1.0 ), frame.view ) ), frame.proj );
		let ndcEnd = clipEnd.xy / max( clipEnd.w, 1e-4 );
		let uvR = float2( ndcEnd.x * 0.5 + 0.5, ndcEnd.y * -0.5 + 0.5 );
		let onScreen = all( uvR > (float2)(0.0) ) && all( uvR < (float2)(1.0) );
		var uvF = screenUV;
		var dR = 0.0;
		var sceneCol = (float3)(0.0);
		var found = false;
		if ( ! found ) {
			// nothing under the water there (shallows above the clip height, off screen): the opaque copy,
			// where the refracted sample lies behind the water surface, else the unrefracted pixel
			let dO = _waterSceneDepthAt( uvR );
			let valid = onScreen && ! isSky( dO ) && surfViewZ + viewDepth( dO ) > WATER_BEHIND;
			uvF = twSelect( screenUV, uvR, valid );
			dR = twSelect( _waterSceneDepthAt( screenUV ), dO, valid );
			sceneCol = waterSceneColor.SampleLevel( smpLinearClamp, uvF, 0.0 ).rgb;
		} else {
			// Thin water (the swash film on the sand): the refraction offset is a few pixels at most and
			// nothing can stand between the film and the sand, so the opaque pass's own image of the sand
			// is the right one: it has the wet swash sand and its ripples, which the refraction image
			// draws as plain seabed and leaves out altogether above its clip height (0.4 m). Switching
			// between the two there drew a hard straight line across the wet sand along that height.
			let filmW = 1.0 - smoothstep( 0.04, 0.3, thickness );
			if ( filmW > 0.0 ) {
				let dO = _waterSceneDepthAt( uvR );
				let uvO = twSelect( screenUV, uvR, onScreen && ! isSky( dO ) && surfViewZ + viewDepth( dO ) > WATER_BEHIND );
				sceneCol = lerp( sceneCol, waterSceneColor.SampleLevel( smpLinearClamp, uvO, 0.0 ).rgb, filmW );
			}
		}
		// (a branch: select() would evaluate the sky for every pixel)
		if ( thruCrest ) { sceneCol = skyReflectionRadiance( normalize( float3( Tv.x, max( abs( Tv.y ), 0.03 ), Tv.z ) ) ); }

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
		pathLen = min( clamp( pathLen, 0.0, 400.0 ), crestT );
		dbgPath = pathLen;
		dbgScene = sceneCol;
		dbgSrc = twSelect( float3( 1.0, 0.0, 0.0 ), float3( 0.0, 1.0, 0.0 ), found );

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
		var transmitted = sceneCol * Tview * ( 1.0 - 0.3 * lipW ) + inSun + inAmb + sss;
		// foam's key: Ponlai's foam takes twice the shadow's light (FOAM_SHADOW_GAIN)
		var foamKey = sunLight;
		if ( ponlaiSea ) {
			// Water.ts water body: Lee et al.'s shallow-water model along the refracted view (WATER_BODY),
			// the key in the body taking half the shadow over deep water (SHADOW_BODY)
			let bodyShare = lerp( 1.0, 0.5, smoothstep( 2.0, 8.0, thickness ) );
			let bodyLight = frame.sunColor * lerp( 1.0, keyShadow, bodyShare );
			let bbW = PONLAI_BB + PONLAI_SURF_BUBBLES * aer;
			let kappa = PONLAI_SIG_A + bbW;
			let ub = bbW / kappa;
			let rrsDeep = ( ub * 0.170 + 0.084 ) * ub;
			let duColumn = sqrt( ub * 2.4 + 1.0 ) * 1.03;
			let duFloor = sqrt( ub * 5.4 + 1.0 ) * 1.04;
			let depthV = pathLen * muV;
			// RefractedSun.ts refractedSunBeamScale: the refracted beam's cosine over its area
			let muRefr = sqrt( max( 1.0 - ( 1.0 - L.y * L.y ) / ( PONLAI_IOR * PONLAI_IOR ), 0.0 ) );
			let beam = max( L.y, 0.0 ) / max( muRefr, 1e-5 );
			let edSun = bodyLight * ( 1.0 - fresnelDielectric( max( L.y, 0.02 ), PONLAI_IOR ) ) * beam * muS;
			let edSky = twSkyIrradiance() * ( PI * PONLAI_SKY_INTO_WATER );
			let floorSeen = sceneCol * exp( - kappa * duFloor * pathLen );
			let bodySun = edSun * rrsDeep * ( 1.0 - exp( - kappa * ( depthV / muS + duColumn * pathLen ) ) );
			let bodySky = edSky * rrsDeep * ( 1.0 - exp( - kappa * ( depthV * PONLAI_SKY_PATH + duColumn * pathLen ) ) );
			let upwelling = floorSeen + bodySun + bodySky;
			let rrs = min( ponlaiLum( upwelling ) / max( ponlaiLum( edSun + edSky ), 1e-6 ), PONLAI_RRS_MAX );
			transmitted = upwelling * ( 1.0 / ( PONLAI_IOR * PONLAI_IOR ) ) / ( 1.0 - rrs * 1.5 );
			foamKey = frame.sunColor * min( keyShadow * 2.0, 1.0 );
		}

		// ---- foam
		// foam: bright diffuse scatterer (albedo ~0.85), wrapped sun + sky irradiance (skyIrradiance = E/PI)
		let foamLit = ( foamKey * ( max( dot( N, L ), 0.0 ) * 0.75 + 0.25 ) * INV_PI + twSkyIrradiance() * 0.95 ) * 0.85;
		let foamCol = foamLit * mat.foamIntensity;

		// a thin bright rim just behind the edge: the rounded bead catches the sky
		let rim = smoothstep( 0.0, 0.025, frontD ) * smoothstep( 0.1, 0.035, frontD ) * uprush;
		let water = lerp( transmitted, reflCol, reflWeight ) + sunSpec + skyRefl * ( 0.22 * rim );
		let shaded = lerp( water, foamCol + sunSpec * 0.05, sat( foam ) );
		// fade into the sand right at the leading edge (anti-aliased by the film thickness)
		let edgeAA = smoothstep( 0.0, max( fwidth( thickness ) * 1.5, 0.004 ), thickness );
		// contact shadow: the sand just ahead of the advancing edge is darkened (the bead's
		// shadow and the wetting front), fading within ~15 cm
		outCol = shaded;
		if ( edgeAA < 1.0 ) {
			let contact = smoothstep( -0.16, -0.005, frontD ) * ( 1.0 - edgeAA ) * uprush;
			let sandC = waterSceneColor.SampleLevel( smpLinearClamp, screenUV, 0.0 ).rgb * ( 1.0 - 0.3 * contact );
			outCol = lerp( sandC, shaded, edgeAA );
		}
		// the haze over the sea (r_tidewaterPonlaiSea), from the camera's height over the sea: upstream's
		// medium lies on its sea (Ponlai y = 0), the fog layer's ground with it
		if ( ponlaiSea && twPonlaiHazeParams.flags.x > 0.5 ) {
			outCol = ponlaiSeaHaze( outCol, - V, dist, frame.cameraPos.y );
		}

	} else {

		// ================= BELOW WATER (looking up at the surface) =================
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
		let deepCol = eSunU * ( sigS * phR + albedoMS * sigT * INV_PI ) / kS
			+ twSkyIrradiance() * PI * ( sigS * ( 1.0 / ( 4.0 * PI ) ) + albedoMS * sigT * INV_PI ) / kA;

		// objects above the water seen through Snell's window (from the viewport)
		let sceneDepthC = _waterSceneDepthAt( screenUV );
		let sceneZ = - viewDepth( sceneDepthC );
		let hasObj = posV.z - sceneZ > 0.0 && sceneZ > - frame.twFar * 0.9;
		let objCol = waterSceneColor.SampleLevel( smpLinearClamp, screenUV, 0.0 ).rgb;
		let transmittedU = twSelect( skyT, objCol, hasObj );

		let foamUnder = ( twSkyIrradiance() + sunLight * 0.5 ) * 0.25;
		outCol = lerp( transmittedU * ( 1.0 - F ) + deepCol * F, foamUnder, sat( foam ) * 0.7 );

	}

	// debug views: 1 = back faces red, 2 = normals, 3 = foam, 7 = the seabed seen through, 12 = its source
	let dbg = mat.debugMode;
	var res = min( outCol, (float3)(16000.0) );
	if ( dbg == 1 ) {
		res = twSelect( float3( 50.0, 0.0, 0.0 ), res, twIn.front );
	} else if ( dbg == 2 ) {
		res = Nview * 0.5 + 0.5;
	} else if ( dbg == 3 ) {
		res = (float3)(foam);
	} else if ( dbg == 4 ) {
		let nanN = Nup.x != Nup.x || Nup.y != Nup.y || Nup.z != Nup.z;
		let nanL = lagXZ.x != lagXZ.x || lagXZ.y != lagXZ.y;
		let big = length( surf.slopes ) > 4.0;
		res = float3( twSelect( 0.0, 1.0, nanN ), twSelect( 0.0, 1.0, nanL ), twSelect( 0.0, 1.0, big ) ) + 0.05;
	} else if ( dbg == 10 ) {
		res = (float3)(ssrW);
	} else if ( dbg == 6 ) {
		res = float3( dbgPath * 0.02, 0.0, 0.0 );
	} else if ( dbg == 9 ) {
		let sceneDepthC = _waterSceneDepthAt( screenUV );
		let dz = - viewDepth( sceneDepthC );
		res = float3( sceneDepthC * 100.0, - dz * 0.02, - posV.z * 0.02 );
	} else if ( dbg == 8 ) {
		res = float3( 0.0, vDepth * 0.02, 0.0 );
	} else if ( dbg == 7 ) {
		res = dbgScene;
	} else if ( dbg == 13 ) {
		res = dbgRefr;
	} else if ( dbg == 12 ) {
		// green: the refraction image, red: the opaque copy (nothing below the water there in the image)
		res = dbgSrc;
	} else if ( dbg == 11 ) {
		// surf foam sources: whitewater of the breaking wave (r), foam carried by the shore sim (g), clear plunging face (b)
		res = float3( twIn.vs.vShoreFoam, simState.x, twIn.vs.vSurfMask.x );
	} else if ( dbg == 5 ) {
		res = float3( frac( lagXZ.x * 0.1 ), frac( vHeight ), frac( lagXZ.y * 0.1 ) );
	}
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
	if ( twDjkClipped( vs.worldPos ) ) { discard; }
	return twOut;
}

// DinurdoJK: Tidewater's scene.waterMask target as its own pass (the host ocean pass has a
// single colour target). Redrawn over the water's own depth (GreaterEqual, no write); the
// classification is materialOutput's, with the jacobian of waterSurfaceFragment.
[shader("fragment")] float4 fs_mask( VSOut vs, bool front : SV_IsFrontFace ) : SV_Target0 {
	let lagXZ = vs.vLagXZ;
	let depth = vs.vSeaDepth;
	let rough = seaDetailSample( lagXZ ).rough;
	var d = (float4)(0.0);
	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 0 ].x, float(0)) ) * ( waterSurfaceCascadeAttenuation( 0, depth ) );
	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 1 ].x, float(1)) ) * ( waterSurfaceCascadeAttenuation( 1, depth ) * lerp( 1.0, rough, 0.4 ) );
	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 2 ].x, float(2)) ) * ( waterSurfaceCascadeAttenuation( 2, depth ) * rough );
	d += oceanDerivatives.Sample( smpAniso4Repeat, float3(lagXZ / ocean.sizes[ 3 ].x, float(3)) ) * ( waterSurfaceCascadeAttenuation( 3, depth ) * rough );
	d *= waterSurface.amplitude;
	let jac = ( d.z + 1.0 ) * ( d.w + 1.0 );
	let camH = frame.cameraPos.y - waterQueryCameraState().x;
	let folded = jac < 0.1;
	let nearSurface = abs( camH ) < 1.5;
	let viewFromBelow = twSelect( camH < 0.0, ! front, nearSurface && ! folded );
	if ( twDjkClipped( vs.worldPos ) ) { discard; }
	return float4( twSelect( 0.0, 1.0, viewFromBelow ), 1.0, 0.0, 1.0 );
}

// DinurdoJK: r_showtris ocean wireframe (PolygonMode::Line), the colour of the other native oceans'.
[shader("fragment")] float4 fs_wire( VSOut vs ) : SV_Target0 {
	if ( twDjkClipped( vs.worldPos ) ) { discard; }
	return float4( 0.0, 0.9, 1.0, 1.0 );
}
