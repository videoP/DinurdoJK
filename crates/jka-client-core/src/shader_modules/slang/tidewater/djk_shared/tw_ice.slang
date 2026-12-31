// Frozen water (r_waterFrozen): grease-ice slush and pancake floes, shared by the Tidewater ocean
// (WaterMaterial__depthFull) and the lakes (blue-water-gpu lake_frozen.slang). The host fills
// `twIceHost` before calling in, and defines `float twFloeShore(float2 centre)`: 1 a whole floe,
// 0 none, at `centre` (world metres x, z).
struct TwIceHost {
	float time;      // seconds, for the slush's 3 s orbit
	float2 drift;    // metres the cover has drifted: 2.5% of the wind speed, downwind
	float3 sunColor; // the key's irradiance
	float frozen;    // floe coverage
	float floeScale; // r_waterFrozenFloeScale
	float4 room;     // a 1: a room's light, rgb E / PI, takes the sun's place
};
static TwIceHost twIceHost;
static const float TW_ICE_INV_PI = 0.3183098861837907;

// ---------------------------------------------------------------- the study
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
// - q (the study's surge-advected point) is the water's surface point, drifting downwind.
// Light under the cover: tidewater.rs ICE_LIGHT, the same constant.
static const float TW_ICE_LIGHT = 0.25;
// The base slush covers the whole sea whenever r_waterFrozen is on (the value is the floe coverage).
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
	o.q = lagXZ + twIceHost.drift;
	let q = o.q;
	// study main: t = 2 pi fract( uTime / 3 )
	let t = 6.2831853 * frac( twIceHost.time / 3.0 );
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
// in floe units: metres / twIceHost.floeScale (r_waterFrozenFloeScale; 1 = the study's size).
// DinurdoJK: flat discs (the study traces the relief as a height field; the rims show through
// the normal and the self-shadow only), floes present only inside the r_waterFrozen patches.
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
// r_waterFrozen threshold. Evaluated per candidate floe, so kept to two noise lookups.
float twFloeField( float2 world ) {
	let n = twIceNoise( world * ( 1.0 / 25.0 ) ) * 0.65 + twIceNoise( world * ( 1.0 / 11.0 ) + 7.3 ) * 0.35;
	return saturate( ( n - 0.5 ) * 2.4 + 0.5 );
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
	let S = max( twIceHost.floeScale, 0.05 );
	let p = q / S;
	let fp = max( footprint / S, 1e-4 );
	let thr = ( 1.0 - saturate( twIceHost.frozen ) ) * 1.1 - 0.05;
	// floes smaller than a few pixels: the packing's area share (0.51) over the patches (ours)
	let far = smoothstep( 0.15, 0.6, fp );
	let Lxz = float2( L.x, L.z );
	let Ly = max( L.y, 0.05 );
	let drift = twIceHost.drift;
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
	let S = max( twIceHost.floeScale, 0.05 ) * f.k;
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
	let sun = twIceHost.sunColor * ( TW_ICE_INV_PI * seaShadow ); // the study's sun
	var col = albedo * ( float3( 0.147, 0.223, 0.299 ) * e + sun * max( dot( N, L ), 0.0 ) * ( 0.11 + 0.89 * sh ) );
	if ( twIceHost.room.a > 0.5 ) { col += albedo * twIceHost.room.rgb; }
	col += float3( 0.063, 0.107, 0.123 ) * h.y * ( 0.35 + 0.65 * wet ) * ( 0.45 + 0.55 * sh ) * e;
	col += float3( 0.017, 0.035, 0.051 ) * ( 1.0 - frost ) * wet * e;
	col += sun * pow( max( 0.0, dot( N, normalize( V + L ) ) ), 92.0 ) * ( 0.32 - 0.21 * frost ) * sh;
	return col;
}

// study 207-223 (the slush, with the floes' contact and shadows), then the floes over it.
// Nwave: the FFT wave's normal (the study's -nw). seaShadow: the sea's sun shadow.
float3 twIceShade( TwSlush s, TwFloes f, float footprint, float3 Nwave, float3 V, float3 L, float seaShadow ) {
	// the study's sun is sunColor / pi; e: its luminance over the study sun's (1.3807)
	var e = dot( twIceHost.sunColor, float3( 0.2126, 0.7152, 0.0722 ) ) * ( TW_ICE_INV_PI / 1.3807 );
	if ( twIceHost.room.a > 0.5 ) { e = dot( twIceHost.room.rgb, float3( 0.2126, 0.7152, 0.0722 ) ); }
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
	col += twIceHost.sunColor * TW_ICE_INV_PI * ( 2.5 * pow( RdL, 151.0 ) + 0.24 * pow( RdL, 25.0 ) ) * shade;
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
	return lerp( lerp( 0.35, 0.12, saturate( slush + chips ) ), 0.05, f.alpha );
}
