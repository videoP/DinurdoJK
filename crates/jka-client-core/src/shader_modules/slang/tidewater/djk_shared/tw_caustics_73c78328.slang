#ifndef TW_SHARED_73C78328E63D
#define TW_SHARED_73C78328E63D
// ---- caustics

// the blur level is the least filtering; with a footprint, each gradient is stretched to at
// least that level's texel size
float2 _causticsStretch( float2 g, float minLen ) { return g * max( minLen / max( length( g ), 1e-9 ), 1.0 ); }
float4 _causticsFetchFine( float2 uv, float lvl, float2 gdx, float2 gdy, bool useGrad ) {
	if ( ! useGrad ) { return causticsFineTex.SampleLevel( smpAnisoRepeat, uv, lvl ); }
	let minLen = exp2( lvl ) / 512.0;
	return causticsFineTex.SampleGrad( smpAnisoRepeat, uv, _causticsStretch( gdx / 7.1, minLen ), _causticsStretch( gdy / 7.1, minLen ) );
}
float4 _causticsFetchBroad( float2 uv, float lvl, float2 gdx, float2 gdy, bool useGrad ) {
	if ( ! useGrad ) { return causticsBroadTex.SampleLevel( smpAnisoRepeat, uv, lvl ); }
	let minLen = exp2( lvl ) / 256.0;
	return causticsBroadTex.SampleGrad( smpAnisoRepeat, uv, _causticsStretch( gdx / 33.3, minLen ), _causticsStretch( gdy / 33.3, minLen ) );
}

// gust / slick factor of the caustics at xz (1 without sea detail)
float causticsDetailK( float2 xz ) {
	let det = seaDetailSample( xz );
	return lerp( 0.55, 1.25, det.gust ) * ( 1.0 - det.slick * 0.6 );
}

// mono: one fine lookup instead of three (no chromatic dispersion); ownK: detailK is evaluated here
float3 _causticsSample( float3 P, float depth, float level, float2 slope, float foam, bool hasFoam, float2 gdx, float2 gdy, bool useGrad, bool mono, bool ownK, float detailK ) {
	// the light reaching this point entered the water up-sun along the refracted sun ray
	let n = normalize( float3( - slope.x, 1.0, - slope.y ) );
	let Ls = refract( - frame.sunDir, n, 1.0 / 1.333 );
	let tDown = max( - Ls.y, 0.15 );
	let entry = P.xz - Ls.xz * ( depth / tDown );
	return _causticsAt( entry, Ls.xz, depth, level, foam, hasFoam, gdx, gdy, useGrad, mono, ownK, detailK );
}

// DinurdoJK: split from _causticsSample for receivers that find the entry point themselves (the corals'
// vertex stage). side: the horizontal direction of the light under water, any length.
float3 _causticsAt( float2 entry, float2 side, float depth, float level, float foam, bool hasFoam, float2 gdx, float2 gdy, bool useGrad, bool mono, bool ownK, float detailK ) {
	// foam and bubble clouds scatter the light back up: the floor under them is shaded
	let shade = twSelect( 1.0, 1.0 - sat( foam ) * 0.6, hasFoam );
	// DinurdoJK: r_waterCaustics 0 reads no map (they are not drawn then).
	if ( caustics.strength <= 0.0 ) { return (float3)( shade ); }
	// deeper -> softer (finite sun disk + forward scattering)
	let blur = twSelect( clamp( depth * 0.4 - 0.2, 0.0, 3.0 ), level, level >= 0.0 );
	let wD = sat( ( depth - 1.2 ) / 2.8 ); // blend between the two focal planes

	let uvF = entry / 7.1;
	let tg = _causticsFetchFine( uvF, blur, gdx, gdy, useGrad );
	let g = lerp( tg.x, tg.y, wD );
	var r = g;
	var b = g;
	if ( ! mono ) {
		// slight chromatic dispersion: each color lands a little apart along the sun direction
		let disp = normalize( side + float2( 1e-4, 0.0 ) ) * ( depth * 0.0035 );
		let tr = _causticsFetchFine( uvF + disp / 7.1, blur, gdx, gdy, useGrad );
		let tb = _causticsFetchFine( uvF - disp / 7.1, blur, gdx, gdy, useGrad );
		r = lerp( tr.x, tr.y, wD );
		b = lerp( tb.x, tb.y, wD );
	}
	let broad = _causticsFetchBroad( entry / 33.3, 1.5, gdx, gdy, useGrad );
	let br = lerp( broad.x, broad.y, sat( depth / 9.0 ) );
	let c = float3( r, g, b ) * lerp( 1.0, br, 0.6 );

	// no caustics right at the surface, strongest in the first metres, fading with depth
	var k = smoothstep( 0.03, 0.5, depth ) * exp( depth * -0.06 ) * caustics.strength;
	// DinurdoJK: the caller says which, at compile time. Upstream's select() on the sign of detailK read the
	// noise five times and dropped it whenever the baked factor was passed in.
	if ( ownK ) { k *= causticsDetailK( entry ); } else { k *= detailK; }
	if ( hasFoam ) { k *= 1.0 - sat( foam ); }
	return lerp( (float3)(1.0), c, k ) * shade;
}

float3 causticsSample( float3 P, float depth, float2 slope, float foam, float2 gdx, float2 gdy ) {
	return _causticsSample( P, depth, -1.0, slope, foam, true, gdx, gdy, true, false, true, 0.0 );
}

// DinurdoJK: the colour fringe is depth * 0.0035 m wide. Inside one pixel, one fine lookup gives the same
// picture as three.
bool causticsFringeHidden( float depth, float2 gdx, float2 gdy ) { return depth * 0.0035 < min( length( gdx ), length( gdy ) ); }

float3 causticsSampleBaked( float3 P, float depth, float2 slope, float foam, float2 gdx, float2 gdy, float detailK ) {
	return _causticsSample( P, depth, -1.0, slope, foam, true, gdx, gdy, true, causticsFringeHidden( depth, gdx, gdy ), false, detailK );
}

// without the chromatic dispersion (one fine lookup): the water's refraction source, seen blurred
float3 causticsSampleBakedMono( float3 P, float depth, float2 slope, float foam, float2 gdx, float2 gdy, float detailK ) {
	return _causticsSample( P, depth, -1.0, slope, foam, true, gdx, gdy, true, true, false, detailK );
}

float3 causticsSampleLevel( float3 P, float depth, float level ) {
	return _causticsSample( P, depth, level, (float2)(0.0), 0.0, false, (float2)(0.0), (float2)(0.0), false, false, true, 0.0 );
}

float3 causticsSampleShaft( float3 P, float depth, float level, float detailK ) {
	return _causticsSample( P, depth, level, (float2)(0.0), 0.0, false, (float2)(0.0), (float2)(0.0), false, true, false, detailK );
}
#endif
