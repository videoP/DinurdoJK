#ifndef TW_SHARED_9AB15D07B87E
#define TW_SHARED_9AB15D07B87E
// ---- seaDetail
// DinurdoJK: TW_SLICKS 0 compiles the calm streaks out (r_tidewaterSlicks 0). Otherwise slickAmount
// scales them; upstream is 1. Upstream's windrows are gone: tw_wind_foam.slang draws the wind's foam lines.
#ifndef TW_SLICKS
#define TW_SLICKS 1
#endif

struct SeaDetailSample { float rough; float gust; float slick;};
SeaDetailSample twMakeSeaDetailSample( float a0, float a1, float a2 ) {
    SeaDetailSample r; r.rough = a0; r.gust = a1; r.slick = a2; return r;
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

	var rough = lerp( 0.5, 1.5, gust );
#if TW_SLICKS
	rough *= 1.0 - slick * 0.8;
#endif
	return twMakeSeaDetailSample( rough, gust, slick );
}
#endif
