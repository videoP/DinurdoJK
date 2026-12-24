#ifndef TW_SHARED_9AB15D07B87E
#define TW_SHARED_9AB15D07B87E
// ---- seaDetail
// DinurdoJK: TW_SLICKS 0 compiles the calm streaks out (r_tidewaterSlicks 0): the slick bands and
// the ripple damping of the windrows. Otherwise slickAmount scales both; upstream is 1.
#ifndef TW_SLICKS
#define TW_SLICKS 1
#endif

struct SeaDetailSample { float rough; float gust; float slick; float streak;};
SeaDetailSample twMakeSeaDetailSample( float a0, float a1, float a2, float a3 ) {
    SeaDetailSample r; r.rough = a0; r.gust = a1; r.slick = a2; r.streak = a3; return r;
}


// hardware bilinear, repeat-wrapped (the shared sampler: no binding of its own)
float4 seaDetailLoad( float2 uv ) {
	return seaDetailNoise.SampleLevel( smpLinearRepeat, uv, 0.0 );
}

SeaDetailSample seaDetailSample( float2 xz ) {
	let p = xz - seaDetailParams.offset;

	// gusts: two octaves (~600 m and ~230 m features), the second slowly morphing
	let g1 = seaDetailLoad( p / 620.0 ).x;
	let g2 = seaDetailLoad( p / 230.0 + float2( frame.time * 0.0009, 0.37 ) ).y;
	let gustRaw = g1 * 0.62 + g2 * 0.38;
	let gust = sat( ( gustRaw - 0.5 ) * 2.4 * seaDetailParams.gustAmount + 0.5 );

	// wind-aligned frame, lightly domain-warped so bands meander
	let w = frame.windDir;
	let along = dot( xz, w );
	let across = dot( xz, float2( - w.y, w.x ) ) + ( g2 - 0.5 ) * 26.0;

	// slicks: long bands, strongest in light wind, torn apart by gusts
	var slick = 0.0;
#if TW_SLICKS
	if ( seaDetailParams.slickAmount > 0.0 ) {
		let sl = seaDetailLoad( float2( along / 1100.0, across / 70.0 ) ).z;
		let calmWind = smoothstep( 13.0, 4.0, frame.windSpeed );
		slick = smoothstep( 0.64, 0.76, sl ) * ( 1.0 - gust * 0.8 ) * calmWind * seaDetailParams.slickAmount;
	}
#endif

	// windrows: thin foam lines ~10 m apart that come and go along their length
	let st = seaDetailLoad( float2( along / 380.0, across / 11.0 ) + float2( 0.13, 0.71 ) ).w;
	let breakUp = seaDetailLoad( float2( along / 140.0, across / 40.0 ) + float2( 0.51, 0.29 ) ).x;
	let freshWind = smoothstep( 6.0, 12.0, frame.windSpeed );
	let streak = smoothstep( 0.68, 0.82, st ) * smoothstep( 0.4, 0.62, breakUp ) * freshWind * seaDetailParams.streakAmount;

	// windrows show mostly as smooth lanes (surfactant and debris collect in the convergence lines
	// and damp the ripples), with only a trace of foam
	var rough = lerp( 0.5, 1.5, gust );
#if TW_SLICKS
	rough *= ( 1.0 - slick * 0.8 ) * ( 1.0 - streak / max( seaDetailParams.streakAmount, 1e-3 ) * 0.45 * seaDetailParams.slickAmount );
#endif
	return twMakeSeaDetailSample( rough, gust, slick, streak );
}
#endif
