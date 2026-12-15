// Tidewater ReefMaterials.js, adapted to DinurdoJK's camera and forward scene.
// Upstream MIT license: see LICENSE-Tidewater.txt.
struct Frame { view_proj: mat4x4f, eye_time: vec4f, sun: vec4f, sun_color: vec4f, wind: vec4f };
@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var reefNoise: texture_3d<f32>;
@group(0) @binding(2) var smpLinearRepeat: sampler;
struct Out {
 @builtin(position) clip: vec4f,
 @location(0) world: vec3f, @location(1) local: vec3f,
 @location(2) normal: vec3f, @location(3) data: vec4f,
 @location(4) @interpolate(flat) colors: vec2f,
 @location(5) @interpolate(flat) info: vec3f,
};

const PI: f32 = 3.141592653589793;
const TWO_PI: f32 = 6.283185307179586;
const INV_PI: f32 = 0.3183098861837907;
const EPS: f32 = 1e-5;

fn sat( x: f32 ) -> f32 { return clamp( x, 0.0, 1.0 ); }
fn sat3( x: vec3f ) -> vec3f { return clamp( x, vec3f( 0.0 ), vec3f( 1.0 ) ); }
fn pow2( x: f32 ) -> f32 { return x * x; }
fn pow4( x: f32 ) -> f32 { let y = x * x; return y * y; }
fn pow5( x: f32 ) -> f32 { let y = x * x; return y * y * x; }
fn luminance( c: vec3f ) -> f32 { return dot( c, vec3f( 0.2126, 0.7152, 0.0722 ) ); }
fn remap( x: f32, a: f32, b: f32, c: f32, d: f32 ) -> f32 { return c + ( x - a ) * ( d - c ) / ( b - a ); }
fn remapClamp( x: f32, a: f32, b: f32, c: f32, d: f32 ) -> f32 { return mix( c, d, sat( ( x - a ) / ( b - a ) ) ); }
fn rotate2( v: vec2f, a: f32 ) -> vec2f { let c = cos( a ); let s = sin( a ); return vec2f( c * v.x - s * v.y, s * v.x + c * v.y ); }

// ---- hashes

fn pcg( v: u32 ) -> u32 {
	let state = v * 747796405u + 2891336453u;
	let word = ( ( state >> ( ( state >> 28u ) + 4u ) ) ^ state ) * 277803737u;
	return ( word >> 22u ) ^ word;
}
fn pcg3( v0: vec3u ) -> vec3u {
	var v = v0 * 1664525u + 1013904223u;
	v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
	v ^= v >> vec3u( 16u );
	v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
	return v;
}
fn u32ToUnit( h: u32 ) -> f32 { return f32( h >> 8u ) * ( 1.0 / 16777216.0 ) + ( 0.5 / 16777216.0 ); }
// float hash in [0, 1) of a float seed (TSL hash())
fn hash11( p: f32 ) -> f32 { return u32ToUnit( pcg( bitcast<u32>( p ) ^ 0x9e3779b9u ) ); }
fn hash21( p: vec2f ) -> f32 { return u32ToUnit( pcg( bitcast<u32>( p.x ) ^ pcg( bitcast<u32>( p.y ) ) ) ); }
fn hash31( p: vec3f ) -> f32 { return u32ToUnit( pcg3( bitcast<vec3u>( p ) ).x ); }
fn hash22( p: vec2f ) -> vec2f {
	let h = pcg3( vec3u( bitcast<vec2u>( p ), 0x51ed270bu ) );
	return vec2f( u32ToUnit( h.x ), u32ToUnit( h.y ) );
}
fn hash33( p: vec3f ) -> vec3f {
	let h = pcg3( bitcast<vec3u>( p ) );
	return vec3f( u32ToUnit( h.x ), u32ToUnit( h.y ), u32ToUnit( h.z ) );
}
fn hashU( a: u32, b: u32 ) -> f32 { return u32ToUnit( pcg( a ^ pcg( b ) ) ); }
fn ihash3( p: vec3i ) -> vec3u { return pcg3( bitcast<vec3u>( p ) ); }

// Jimenez interleaved gradient noise at a pixel (0..1)
fn interleavedGradientNoise( px: vec2f ) -> f32 { return fract( 52.9829189 * fract( dot( px, vec2f( 0.06711056, 0.00583715 ) ) ) ); }

// i-th of n points of a Vogel disc (unit radius), rotated by phi
fn vogelDiskSample( i: i32, n: i32, phi: f32 ) -> vec2f {
	let r = sqrt( ( f32( i ) + 0.5 ) / f32( n ) );
	let theta = f32( i ) * 2.399963229728653 + phi;
	return vec2f( cos( theta ), sin( theta ) ) * r;
}

// ---- gradient noise: MaterialX (three's MaterialXNoise.js) bit for bit — the same Jenkins
// lookup3 hash, gradients, quintic fade and gradient scales (0.6616 in 2D, 0.982 in 3D), so the
// procedural patterns land where they did in the three.js version.

fn _mxRotl( x: u32, k: u32 ) -> u32 { return ( x << k ) | ( x >> ( 32u - k ) ); }
fn _mxFinal( a0: u32, b0: u32, c0: u32 ) -> u32 {
	var a = a0; var b = b0; var c = c0;
	c ^= b; c -= _mxRotl( b, 14u );
	a ^= c; a -= _mxRotl( c, 11u );
	b ^= a; b -= _mxRotl( a, 25u );
	c ^= b; c -= _mxRotl( b, 16u );
	a ^= c; a -= _mxRotl( c, 4u );
	b ^= a; b -= _mxRotl( a, 14u );
	c ^= b; c -= _mxRotl( b, 24u );
	return c;
}
fn mxHash2( x: i32, y: i32 ) -> u32 { let s = 0xdeadbeefu + ( 2u << 2u ) + 13u; return _mxFinal( s + u32( x ), s + u32( y ), s ); }
fn mxHash3( x: i32, y: i32, z: i32 ) -> u32 { let s = 0xdeadbeefu + ( 3u << 2u ) + 13u; return _mxFinal( s + u32( x ), s + u32( y ), s + u32( z ) ); }
fn _mxGrad2( hash: u32, x: f32, y: f32 ) -> f32 {
	let h = hash & 7u;
	let u = select( y, x, h < 4u );
	let v = 2.0 * select( x, y, h < 4u );
	return select( u, - u, ( h & 1u ) != 0u ) + select( v, - v, ( h & 2u ) != 0u );
}
fn _gradDot3( h: u32, p: vec3f ) -> f32 {
	let hh = h & 15u;
	let u = select( p.y, p.x, hh < 8u );
	let v = select( select( p.z, p.x, hh == 12u || hh == 14u ), p.y, hh < 4u );
	return select( u, - u, ( hh & 1u ) != 0u ) + select( v, - v, ( hh & 2u ) != 0u );
}
fn _fade3( t: vec3f ) -> vec3f { return t * t * t * ( t * ( t * 6.0 - 15.0 ) + 10.0 ); }
fn _h3( i: vec3i ) -> u32 { return mxHash3( i.x, i.y, i.z ); }

fn perlin3( p: vec3f ) -> f32 {
	let fl = floor( p );
	let i = vec3i( fl );
	let f = p - fl;
	let u = _fade3( f );
	let n000 = _gradDot3( _h3( i ), f );
	let n100 = _gradDot3( _h3( i + vec3i( 1, 0, 0 ) ), f - vec3f( 1.0, 0.0, 0.0 ) );
	let n010 = _gradDot3( _h3( i + vec3i( 0, 1, 0 ) ), f - vec3f( 0.0, 1.0, 0.0 ) );
	let n110 = _gradDot3( _h3( i + vec3i( 1, 1, 0 ) ), f - vec3f( 1.0, 1.0, 0.0 ) );
	let n001 = _gradDot3( _h3( i + vec3i( 0, 0, 1 ) ), f - vec3f( 0.0, 0.0, 1.0 ) );
	let n101 = _gradDot3( _h3( i + vec3i( 1, 0, 1 ) ), f - vec3f( 1.0, 0.0, 1.0 ) );
	let n011 = _gradDot3( _h3( i + vec3i( 0, 1, 1 ) ), f - vec3f( 0.0, 1.0, 1.0 ) );
	let n111 = _gradDot3( _h3( i + vec3i( 1, 1, 1 ) ), f - vec3f( 1.0, 1.0, 1.0 ) );
	let x0 = mix( mix( n000, n100, u.x ), mix( n010, n110, u.x ), u.y );
	let x1 = mix( mix( n001, n101, u.x ), mix( n011, n111, u.x ), u.y );
	return mix( x0, x1, u.z ) * 0.982;
}
fn perlin2( p: vec2f ) -> f32 {
	let fl = floor( p );
	let X = i32( fl.x ); let Y = i32( fl.y );
	let fx = p.x - fl.x; let fy = p.y - fl.y;
	let u = _fade3( vec3f( fx, fy, 0.0 ) );
	let v0 = _mxGrad2( mxHash2( X, Y ), fx, fy );
	let v1 = _mxGrad2( mxHash2( X + 1, Y ), fx - 1.0, fy );
	let v2 = _mxGrad2( mxHash2( X, Y + 1 ), fx, fy - 1.0 );
	let v3 = _mxGrad2( mxHash2( X + 1, Y + 1 ), fx - 1.0, fy - 1.0 );
	let s1 = 1.0 - u.x;
	return ( ( 1.0 - u.y ) * ( v0 * s1 + v1 * u.x ) + u.y * ( v2 * s1 + v3 * u.x ) ) * 0.6616;
}
fn mx_noise_float3( p: vec3f ) -> f32 { return perlin3( p ); }
fn mx_noise_float2( p: vec2f ) -> f32 { return perlin2( p ); }
// MaterialX vec3 noise: one hash per corner, its three low bytes pick the gradients
fn _mxGrad3v( h: u32, p: vec3f ) -> vec3f { return vec3f( _gradDot3( h & 0xffu, p ), _gradDot3( ( h >> 8u ) & 0xffu, p ), _gradDot3( ( h >> 16u ) & 0xffu, p ) ); }
fn mx_noise_vec3( p: vec3f ) -> vec3f {
	let fl = floor( p );
	let i = vec3i( fl );
	let f = p - fl;
	let u = _fade3( f );
	let n000 = _mxGrad3v( _h3( i ), f );
	let n100 = _mxGrad3v( _h3( i + vec3i( 1, 0, 0 ) ), f - vec3f( 1.0, 0.0, 0.0 ) );
	let n010 = _mxGrad3v( _h3( i + vec3i( 0, 1, 0 ) ), f - vec3f( 0.0, 1.0, 0.0 ) );
	let n110 = _mxGrad3v( _h3( i + vec3i( 1, 1, 0 ) ), f - vec3f( 1.0, 1.0, 0.0 ) );
	let n001 = _mxGrad3v( _h3( i + vec3i( 0, 0, 1 ) ), f - vec3f( 0.0, 0.0, 1.0 ) );
	let n101 = _mxGrad3v( _h3( i + vec3i( 1, 0, 1 ) ), f - vec3f( 1.0, 0.0, 1.0 ) );
	let n011 = _mxGrad3v( _h3( i + vec3i( 0, 1, 1 ) ), f - vec3f( 0.0, 1.0, 1.0 ) );
	let n111 = _mxGrad3v( _h3( i + vec3i( 1, 1, 1 ) ), f - vec3f( 1.0, 1.0, 1.0 ) );
	let x0 = mix( mix( n000, n100, u.x ), mix( n010, n110, u.x ), u.y );
	let x1 = mix( mix( n001, n101, u.x ), mix( n011, n111, u.x ), u.y );
	return mix( x0, x1, u.z ) * 0.982;
}
fn mx_fractal_noise_float3( p: vec3f, octaves: i32, lacunarity: f32, diminish: f32 ) -> f32 {
	var r = 0.0; var amp = 1.0; var q = p;
	for ( var i = 0; i < octaves; i++ ) { r += amp * perlin3( q ); amp *= diminish; q *= lacunarity; }
	return r;
}
fn mx_cell_noise_float3( p: vec3f ) -> f32 { let i = vec3i( floor( p ) ); return f32( mxHash3( i.x, i.y, i.z ) ) / f32( 0xffffffffu ); }
fn mx_cell_noise_float2( p: vec2f ) -> f32 { let i = vec2i( floor( p ) ); return f32( mxHash2( i.x, i.y ) ) / f32( 0xffffffffu ); }
// distances to the nearest two feature points (F1, F2), jitter 0..1
fn mx_worley_noise_vec2_3( p: vec3f, jitter: f32 ) -> vec2f {
	let i = vec3i( floor( p ) );
	let f = fract( p );
	var d1 = 1e9; var d2 = 1e9;
	for ( var z = -1; z <= 1; z++ ) { for ( var y = -1; y <= 1; y++ ) { for ( var x = -1; x <= 1; x++ ) {
		let c = vec3i( x, y, z );
		let h = ihash3( i + c );
		let o = vec3f( f32( c.x ), f32( c.y ), f32( c.z ) ) + ( vec3f( u32ToUnit( h.x ), u32ToUnit( h.y ), u32ToUnit( h.z ) ) - 0.5 ) * jitter + 0.5 - f;
		let d = dot( o, o );
		if ( d < d1 ) { d2 = d1; d1 = d; } else if ( d < d2 ) { d2 = d; }
	} } }
	return sqrt( vec2f( d1, d2 ) );
}
fn mx_worley_noise_vec2_2( p: vec2f, jitter: f32 ) -> vec2f {
	let i = vec2i( floor( p ) );
	let f = fract( p );
	var d1 = 1e9; var d2 = 1e9;
	for ( var y = -1; y <= 1; y++ ) { for ( var x = -1; x <= 1; x++ ) {
		let c = vec2i( x, y );
		let h = ihash3( vec3i( i + c, 0 ) );
		let o = vec2f( f32( c.x ), f32( c.y ) ) + ( vec2f( u32ToUnit( h.x ), u32ToUnit( h.y ) ) - 0.5 ) * jitter + 0.5 - f;
		let d = dot( o, o );
		if ( d < d1 ) { d2 = d1; d1 = d; } else if ( d < d2 ) { d2 = d; }
	} }
	return sqrt( vec2f( d1, d2 ) );
}


fn reefUnpackColor( f: f32 ) -> vec3f {
	let u = u32( f + 0.5 ); // the value is exact, but interpolation may leave it a hair below
	let c = vec3f( f32( ( u >> 16u ) & 255u ), f32( ( u >> 8u ) & 255u ), f32( u & 255u ) ) / 255.0;
	return pow( c, vec3f( 2.2 ) );
}

fn rotateQ( q: vec4f, v: vec3f ) -> vec3f { return v + cross( q.xyz, cross( q.xyz, v ) + v * q.w ) * 2.0; }

// bump mapping from a scalar height field (Mikkelsen's surface gradient; the TSL version worked in
// view space, this one in world space: the construction is invariant under the view rotation)
fn bumpNormal( P: vec3f, N: vec3f, height: f32 ) -> vec3f {
	let dpx = dpdx( P ); let dpy = dpdy( P );
	let dhdx = dpdx( height ); let dhdy = dpdy( height );
	let r1 = cross( dpy, N ); let r2 = cross( N, dpx );
	let det = dot( dpx, r1 );
	let grad = sign( det ) * ( dhdx * r1 + dhdy * r2 );
	return normalize( abs( det ) * N - grad );
}

// pixel footprint in meters (computed once per pixel as reefPixel( input.world ) at the top), and a
// 1 -> 0 fade for patterns of the given spacing
fn reefPixel( P: vec3f ) -> f32 { return length( fwidth( P ) ) * 0.7; }
fn reefFade( spacing: f32, px: f32 ) -> f32 { return 1.0 - smoothstep( 0.25, 0.6, px / spacing ); }

fn reefHue( c: vec3f, n: f32, amount: f32 ) -> vec3f { return c * ( vec3f( 1.0 ) + vec3f( n, n * 0.5, n * -0.5 ) * amount ); }

// cheap packed polyp / corallite bumps (0..1) with about \`spacing\` meters between them
fn reefPolyps( p: vec3f, spacing: f32 ) -> f32 {
	let q = p * ( PI / spacing );
	let w = q + sin( q.yzx * 0.47 ) * 1.4 + sin( q.zxy * 0.29 + 1.7 ) * 1.1;
	return abs( sin( w.x ) * sin( w.y ) * sin( w.z ) );
}

// Round features on a jittered 3D grid of \`size\` meters (one hash per pixel): distance from
// the cell's feature point (0 .. ~0.9) and a random value per cell. The surface slices the
// cells at random heights, so the cups / pits / pores vary in size. Returns ( d, h ).
fn reefCells( p: vec3f, size: f32 ) -> vec2f {
	let q = p / size;
	let h = mx_cell_noise_float3( floor( q ) );
	let c = vec3f( h, fract( h * 7.13 ), fract( h * 3.71 ) ) * 0.3 + 0.35;
	return vec2f( length( fract( q ) - c ), h );
}

// four noise values per fetch; the tile holds 8 noise cells, so sampling at p * k gives
// features of 1 / ( 8 k ) m
fn reefVol( p: vec3f ) -> vec4f { return ( textureSampleLevel( reefNoise, smpLinearRepeat, p, 0.0 ) - 0.5 ) * 2.55; }

@vertex fn vs(@location(0) pos: vec3f, @location(1) normal: vec3f, @location(2) data: vec4f,
 @location(3) origin_scale: vec4f, @location(4) q: vec4f, @location(5) colors_info: vec4f,
 @location(6) stretch_flex: vec4f) -> Out {
 var o: Out;
 let seed=colors_info.z; let scale=stretch_flex.xyz * origin_scale.w;
 var p=pos*scale; o.local=p; o.data=data; o.colors=colors_info.xy;
 o.info=vec3f(seed,colors_info.w,origin_scale.w);
 o.normal=normalize(rotateQ(q, normal/scale));
 let flex=stretch_flex.w;
 if flex < 0.0 {
   let w=pos*3.1+seed*17.0;
   let off=vec3f(sin(w.y*1.7+w.z),sin(w.z*1.3+w.x*1.1)*0.6,sin(w.x*1.9+w.y*0.7));
   p+=off*(-flex*origin_scale.w*(data.x*0.8+0.2));
 }
 var world=rotateQ(q,p)+origin_scale.xyz;
 if flex > 0.0 {
   let ph=frame.eye_time.w*1.7+seed*40.0+data.w*12.0;
   let surge=frame.wind.xy*sin(frame.eye_time.w*0.7-dot(world.xz,frame.wind.xy)*0.35);
   let d=(surge+vec2f(sin(ph),cos(ph*0.77))*0.06)*flex*data.x*data.x;
   world+=vec3f(d.x,-dot(d,d)/(max(world.y-origin_scale.y,0.1)*2.0),d.y);
 }
 o.world=world; o.clip=frame.view_proj*vec4f(world*40.0,1.0); return o;
}
// Diagnostic geometry overlay; use the exact same vertex deformation as the color pass.
@fragment fn fs_wireframe()->@location(0) vec4f {
    return vec4f(1.0, 0.75, 0.12, 1.0);
}
fn lit(c: vec3f,N: vec3f,thin: vec3f,ao: f32)->vec4f {
 let diffuse=max(dot(N,frame.sun.xyz),0.0);
 return vec4f(max(c*(0.28+0.22*ao)+ (c*diffuse+thin)*frame.sun_color.rgb*frame.sun.w,vec3f(0.0)),1.0);
}

@fragment fn fs_hard(input:Out,@builtin(front_facing) front:bool)->@location(0) vec4f {
 let N=normalize(input.normal);

	// everything shared by the branches is computed up front
	let c1 = reefUnpackColor( input.colors.x );
	let c2 = reefUnpackColor( input.colors.y );
	let L = input.local; let D = input.data;
	let seed = input.info.x; let stype = floor( input.info.y + 0.5 );
	let t = D.x; let ao = D.y; let part = D.z; let rnd = D.w;
	let px = reefPixel( input.world );
	let P = L + seed * 17.0;
	let A = reefVol( P * 0.4 ); // ~30 cm features
	let B = reefVol( P * 1.25 + 0.37 ); // ~10 cm features
	let n1 = A.x; let n2 = B.x; // colony-scale mottling, blotches
	let base = reefHue( c1, n1, 0.18 ) * ( 1.0 + n2 * 0.12 );
	var albedo = base;
	var occl = ao;
	var height = 0.0;
	var rough = 0.8;
	var spec = 0.3;
	// light passing through thin tissue (blades, fronds, rods)
	var thin = select( select( 0.0, 0.3, stype == 10.0 || stype == 18.0 || stype == 19.0 ), 0.55, stype == 15.0 || stype == 20.0 );

	// turf-covered dead base where a colony meets the seabed
	let turf = mix( vec3f(0.1119324278369056, 0.08437621154414882, 0.03433980680868217), vec3f(0.16826940018969075, 0.10702310297826761, 0.06124605423161761), smoothstep( -0.3, 0.4, n2 ) );
	let up = sat( N.y );

	if ( stype == 0.0 ) {

		// dead coral framework: algal turf with a sediment veneer on the tops, crustose coralline
		// algae (pink / lavender) spreading over sides and edges, small encrusting colonies and
		// sponges, bio-eroded pits and cracks
		let n3 = A.y; let n4 = B.y;
		// fine speckle and grain (turf filaments, coralline bumps, pores), fetched only where
		// they are resolved (most reef pixels are distant)
		var speck = 0.0; var grainF = 0.0;
		let fs = reefFade( 0.04, px );
		if ( fs > 0.001 ) {
			speck = reefVol( P * 3.2 + 0.71 ).x * fs;
			let fg = reefFade( 0.012, px );
			if ( fg > 0.001 ) {
				let gv = reefVol( P * 12.0 + 1.7 );
				grainF = ( gv.x + gv.y * 0.5 ) * fg;
			}
		}
		let turfC = mix( vec3f(0.14412847085805777, 0.10702310297826761, 0.05780543019106723), vec3f(0.238397573812271, 0.17464740365558504, 0.07618538148130785), smoothstep( -0.4, 0.4, n2 + speck * 0.6 ) );
		var c = mix( base, turfC, smoothstep( -0.3, 0.3, n1 + up * 0.3 ) * 0.7 );
		// sediment veneer on flat tops
		c = mix( c, vec3f(0.39157247774972326, 0.3419144249086609, 0.24620132670783548), smoothstep( 0.82, 0.97, up ) * smoothstep( -0.1, 0.3, A.z ) * 0.55 );
		// coralline crusts
		let cca = smoothstep( 0.05, 0.3, n3 * 0.7 + n4 * 0.5 ) * ( 1.0 - up * 0.5 );
		c = mix( c, c2 * ( 0.88 + speck * 0.2 + grainF * 0.25 ), cca * 0.8 );
		// small encrusting colonies (mustard / brown / olive) with corallites
		let col = smoothstep( 0.18, 0.26, B.z + A.w * 0.25 );
		let colC = mix( mix( vec3f(0.39157247774972326, 0.2788942634768104, 0.06480326669290577), vec3f(0.25415209433082675, 0.14412847085805777, 0.06480326669290577), smoothstep( -0.3, 0.3, A.w ) ), vec3f(0.1946178304415758, 0.20155625379439707, 0.06847816984440017), smoothstep( 0.2, 0.5, A.x ) );
		let colPol = reefPolyps( P, 0.006 ) * reefFade( 0.006, px ) * col;
		c = mix( c, colC * ( 0.8 + colPol * 0.35 + grainF * 0.2 ), col * 0.75 );
		// encrusting sponges on the sides
		let sp = smoothstep( 0.3, 0.38, B.w + A.z * 0.3 ) * ( 1.0 - up * 0.7 );
		let spC = mix( mix( vec3f(0.5271151257058131, 0.13286832155381798, 0.02518685962736163), vec3f(0.39157247774972326, 0.042311410620809675, 0.0295568344378088), smoothstep( -0.2, 0.2, A.y ) ), mix( vec3f(0.1946178304415758, 0.042311410620809675, 0.2232279573168085), vec3f(0.5775804404296506, 0.35153259950043936, 0.02518685962736163), smoothstep( 0.1, 0.3, B.y ) ), smoothstep( 0.2, 0.4, A.w ) );
		c = mix( c, spC, sp * 0.9 );
		// bio-eroded pits of varied size, coral recruits here and there
		let pc = reefCells( P, 0.03 );
		let pitR = pc.y * 0.16 + 0.06;
		let pit = ( 1.0 - smoothstep( pitR, pitR + 0.08, pc.x ) ) * step( 0.55, fract( pc.y * 5.3 ) ) * smoothstep( 0.0, 0.3, - A.w ) * reefFade( 0.045, px );
		let rc = reefCells( P, 0.08 );
		let recruit = ( 1.0 - smoothstep( 0.2, 0.3, rc.x ) ) * step( 0.93, rc.y );
		c = mix( c, mix( vec3f(0.39157247774972326, 0.3049873140698863, 0.06480326669290577), vec3f(0.43415363617474895, 0.1946178304415758, 0.08021982031446832), fract( rc.y * 11.3 ) ), recruit * 0.9 );
		// rugged relief: ridged creases at two scales, rough grain; crevices stay dark
		let r3 = ( 1.0 - abs( n3 ) ) * 2.0 - 1.0;
		let r4 = ( 1.0 - abs( n4 ) ) * 2.0 - 1.0;
		let grain = speck * 1.4;
		let cav = smoothstep( -0.9, 0.2, r4 + grain * 0.4 + grainF * 0.3 );
		c = c * ( 0.88 + speck * 0.25 + grainF * 0.3 ) * ( 1.0 - pit * mix( 0.35, 0.7, pc.y ) ) * mix( 0.72, 1.0, cav );
		albedo = c;
		height = n1 * 0.04 + r3 * 0.016 + r4 * 0.008 + grain * 0.003 + grainF * 0.0018 + col * 0.003
			+ colPol * 0.0008 + sp * 0.002 + recruit * 0.004 - pit * 0.008;
		occl = occl * ( 1.0 - pit * 0.5 ) * mix( 0.65, 1.0, cav );
		rough = 0.95;

	} else if ( stype == 1.0 ) {

		// star coral: packed corallite cups with raised walls, mottled colony tissue
		let fz = reefFade( 0.006, px );
		let cup = reefCells( P, 0.0055 );
		let rim = smoothstep( 0.3, 0.55, cup.x ) * fz;
		let lump = B.z * reefFade( 0.05, px );
		let tone = mix( base, c2, smoothstep( 0.0, 0.3, n1 + n2 * 0.4 ) * 0.7 ) * ( 0.9 + lump * 0.15 );
		albedo = mix( tone * 0.7, tone * 1.12, rim + ( 1.0 - fz ) * 0.5 );
		height = rim * 0.0018 + n2 * 0.004 + lump * 0.004 + n1 * 0.01;
		rough = 0.78;

	} else if ( stype == 2.0 || stype == 3.0 ) {

		// brain corals: meandering valleys (the zero set of warped noise); wide-valley species
		// have a pale groove along the ridge
		let wide = stype == 3.0;
		let freq = select( 52.0, 28.0, wide ) * mix( 0.85, 1.15, fract( seed * 7.3 ) );
		let q = P * freq;
		let wq = q + reefVol( q * 0.03875 + seed ).xyz * 0.9;
		let mn = mx_noise_float3( wq );
		let aa = max( px * freq * 2.2, 1e-4 ); // ~ fwidth( mn ): no derivatives in divergent branches
		let width = select( 0.075, 0.12, wide );
		let ridge = mix( 0.55, smoothstep( width - aa, width + aa, abs( mn ) ), reefFade( 1.0 / freq, px ) );
		let valley = mix( c2, base * 0.55, 0.35 );
		let top = base * 1.15;
		let groove = smoothstep( 0.3, 0.34, abs( mn ) ) * ( 1.0 - smoothstep( 0.36, 0.4, abs( mn ) ) ) * reefFade( 0.5 / freq, px ) * select( 0.7, 1.0, wide );
		albedo = mix( valley, top, ridge ) * ( 1.0 - groove * 0.25 );
		height = ridge * select( 0.0035, 0.006, wide ) - groove * 0.001 + n1 * 0.006;
		rough = 0.7;

	} else if ( stype == 4.0 ) {

		// mustard hill / starlet corals: fine pitted surface, knobby, mottled
		let pit = reefPolyps( P, 0.004 ) * reefFade( 0.004, px );
		let knob = reefPolyps( P + 3.3, 0.025 ) * reefFade( 0.025, px );
		let tone = mix( base, c2, smoothstep( 0.1, 0.4, n1 ) * 0.5 );
		albedo = tone * ( 0.74 + pit * 0.22 + knob * 0.28 );
		height = pit * 0.0008 + knob * 0.006 + n2 * 0.008 + B.z * 0.004;
		rough = 0.75;

	} else if ( stype == 5.0 ) {

		// elkhorn / staghorn: protruding corallites (a rough, bumpy surface), mottled
		// golden-brown tissue, a thin pale growing margin at the very tips
		let fz = reefFade( 0.005, px );
		let bump = reefPolyps( P, 0.005 ) * fz;
		let rough2 = reefVol( P * 4.75 ).x * reefFade( 0.04, px );
		let tip = smoothstep( 0.6, 1.0, part ) * smoothstep( 0.9, 1.0, t );
		let mott = mix( base, base * vec3f( 1.1, 0.95, 0.8 ), smoothstep( -0.3, 0.4, n2 ) );
		albedo = mix( mott, c2, tip * 0.8 ) * ( 0.84 + bump * 0.2 + rough2 * 0.14 );
		height = bump * 0.0016 + rough2 * 0.0025 + n2 * 0.002;
		rough = 0.8;

	} else if ( stype == 6.0 || stype == 9.0 ) {

		// finger / pillar corals: fuzzy with extended polyps, blunt pale tips
		let fzv = reefVol( P * 18.0 );
		let fz = fzv.x * reefFade( 0.008, px ) + fzv.y * reefFade( 0.03, px ) * 0.6;
		let tip = smoothstep( 0.5, 1.0, part );
		albedo = mix( base, c2, tip * 0.6 ) * ( 0.88 + fz * 0.25 );
		height = fz * 0.002;
		rough = 0.95;

	} else if ( stype == 7.0 ) {

		// fire coral: smooth, finely porous, mottled mustard with white growing edges
		let edge = smoothstep( 0.86, 1.0, t ) * ( part * 0.5 + 0.5 );
		let mott = mix( base, base * vec3f( 1.1, 1.0, 0.75 ), smoothstep( -0.3, 0.3, n2 ) );
		let pore = reefPolyps( P, 0.003 ) * reefFade( 0.003, px );
		albedo = mix( mott, c2, edge * 0.85 ) * ( 0.92 + pore * 0.12 );
		height = n2 * 0.004 + B.z * 0.002 + pore * 0.0004;
		rough = 0.6;

	} else if ( stype == 8.0 ) {

		// plate corals: concentric ridges on top, pale growing margin, darker underside
		let r = length( L.xz );
		let ridges = sin( r * 260.0 + n1 * 3.0 ) * reefFade( 0.025, px ) * part;
		let margin = smoothstep( 0.85, 1.0, t );
		albedo = mix( base * mix( 0.55, 1.0, part ), c2, margin * 0.7 ) * ( 1.0 + ridges * 0.08 );
		height = ridges * 0.0012;
		rough = 0.7;

	} else if ( stype == 10.0 ) {

		// sea rods / whips: fuzzy with polyps; tips a little paler
		let fz = reefVol( P * 27.0 ).x * reefFade( 0.006, px );
		albedo = mix( base, c2, smoothstep( 0.6, 1.0, t ) * 0.5 ) * ( 0.85 + fz * 0.25 );
		height = fz * 0.001;
		rough = 0.95;

	} else if ( stype == 11.0 ) {

		// sponges: pores and oscula, a dark inner cavity
		let fz = reefFade( 0.008, px );
		let pc = reefCells( P, 0.009 );
		let pore = ( 1.0 - smoothstep( 0.1, 0.25, pc.x ) ) * fz;
		let inner = part;
		albedo = base * ( 1.0 - pore * 0.45 ) * mix( 1.0, 0.3, inner );
		height = pore * -0.0015 + n2 * 0.004;
		occl = ao * mix( 1.0, 0.45, inner );
		rough = 0.92;

	} else if ( stype == 12.0 ) {

		// long-spined urchin: glossy black spines with faint bands, dark purple test
		let band = ( sin( t * 40.0 ) * 0.5 + 0.5 ) * part * 0.15;
		albedo = mix( c2, c1, part ) + band * 0.02;
		rough = 0.35;
		spec = 1.0;

	} else if ( stype == 13.0 ) {

		// anemone: pale translucent tentacles with coloured tips
		albedo = mix( c1, c2, smoothstep( 0.6, 1.0, t ) * part );
		rough = 0.6;
		spec = 0.6;

	} else if ( stype == 14.0 ) {

		// rubble: bleached fragments and turf-covered pieces
		let bleached = mix( vec3f(0.6583748172794485, 0.6038273388553378, 0.5028864580325687), vec3f(0.4851499400560704, 0.4178850708481375, 0.31398871337571754), n2 * 0.5 + 0.5 );
		let turfed = mix( turf, c2, smoothstep( 0.2, 0.6, n1 ) * 0.6 );
		albedo = mix( turfed, bleached, part );
		height = reefPolyps( P, 0.004 ) * 0.0008 * reefFade( 0.004, px );
		rough = 0.9;

	} else if ( stype == 18.0 ) {

		// lettuce coral: thin brown blades with fine ridges running up to a pale, growing edge
		let r = reefFade( 0.004, px );
		let ridges = sin( ( L.x + L.z ) * 700.0 + n1 * 4.0 ) * r;
		let edgeK = smoothstep( 0.82, 1.0, t );
		albedo = mix( base * ( 0.9 + ridges * 0.08 ), c2, edgeK * 0.75 );
		height = ridges * 0.0007 + n2 * 0.002;
		rough = 0.7;

	} else if ( stype == 19.0 ) {

		// calcareous green algae: segments / tufts dusted with lime, paler at the edges
		let lime = smoothstep( 0.0, 0.6, n2 + t * 0.4 ) * 0.35;
		let tuft = part;
		albedo = mix( base, c2, lime + tuft * 0.2 ) * mix( 0.85, 1.05, rnd );
		rough = 0.85;

	} else if ( stype == 20.0 ) {

		// Sargassum: olive-golden fronds, darker wiry axes, amber gas bladders
		let leaf = select( 0.0, 1.0, part > 0.5 && part < 1.5 );
		let bladder = select( 0.0, 1.0, part > 1.5 );
		let tone = base * mix( 0.8, 1.15, rnd ) * mix( 0.75, 1.05, t );
		albedo = mix( mix( tone * 0.6, tone, leaf ), vec3f(0.39157247774972326, 0.1946178304415758, 0.0295568344378088), bladder * 0.7 );
		rough = 0.55;
		spec = 0.45;

	} else {

		// seagrass: dark bases, epiphyte-covered older tips
		let aged = mix( base, vec3f(0.25415209433082675, 0.20155625379439707, 0.06480326669290577), 0.6 );
		let tip = smoothstep( 0.5, 1.0, t ) * ( fract( rnd * 13.7 ) * 0.7 + 0.3 );
		albedo = mix( base * mix( 0.55, 1.0, smoothstep( 0.0, 0.4, t ) ), aged, tip );
		rough = 0.6;

	}

	// the attached base of colonies is dead, turf-covered skeleton, with a paler growing
	// margin of living tissue just above it
	let colonyK = select( 0.0, 1.0, stype > 0.5 && stype < 9.5 );
	let edge = t + n2 * 0.03;
	let deadBase = ( 1.0 - smoothstep( 0.0, 0.06, edge ) ) * colonyK;
	let margin = smoothstep( 0.04, 0.07, edge ) * ( 1.0 - smoothstep( 0.07, 0.12, edge ) ) * colonyK;
	albedo = mix( albedo, turf, deadBase * 0.9 ) * ( 1.0 + margin * 0.25 );
	// crevices also receive less direct light

    let normal = bumpNormal(input.world, N, height);
    let back = sat(dot(-N, frame.sun.xyz))*0.8+0.2;
    return lit(albedo * mix(0.6,1.0,occl), normal, albedo * thin * back, occl);
}
@fragment fn fs_soft(input:Out,@builtin(front_facing) front:bool)->@location(0) vec4f {
 let N=normalize(input.normal)*select(-1.0,1.0,front);

	let c1 = reefUnpackColor( input.colors.x );
	let c2 = reefUnpackColor( input.colors.y );
	let L = input.local; let D = input.data;
	let seed = input.info.x; let stype = floor( input.info.y + 0.5 ); let sc = input.info.z;
	let t = D.x; let part = D.z; let rnd = D.w;
	let px = reefPixel( input.world );
	let dither = interleavedGradientNoise( input.clip.xy + fract( frame.eye_time.w * 7.3 ) * 97.0 );
	var mask = 1.0;
	var fanAlbedo = vec3f( 0.0 );
	if ( stype == 16.0 ) {

		// fine net of anastomosing branchlets (~7 mm mesh, cells stretched along the radial
		// veins) and main veins forking outward from the stalk. Where the mesh gets too fine
		// to resolve the holes fill in (a solid silhouette): holes cost overdraw.
		let q = L.xy + seed * 3.1;
		let cell = 0.007;
		let resolve = smoothstep( 0.3, 1.0, px / cell );
		let rel = L.xy - vec2f( 0.0, sc * 0.06 );
		let r = length( rel ) / sc;
		let th = atan2( rel.x, rel.y );
		let forks = select( select( 20.0, 10.0, r < 0.48 ), 5.0, r < 0.22 );
		let wv = reefVol( vec3f( r * 0.75, seed * 1.1, q.x * 0.5 ) );
		let vv = abs( fract( th * forks / PI + wv.x * 0.35 ) - 0.5 ) * 2.0;
		let veinW = mix( 0.12, 0.035, r );
		let vein = 1.0 - smoothstep( veinW, veinW + 0.03, vv );
		var strand = select( 0.0, 1.0, dither < 0.72 );
		if ( resolve < 0.98 ) {
			let net = mx_worley_noise_vec2_2( vec2f( q.x, q.y * 0.55 ) / cell, 0.9 );
			let edge = sqrt( net.y ) - sqrt( net.x );
			strand = select( 0.0, 1.0, edge < 0.16 || dither < resolve * 0.72 );
		}
		mask = select( 0.0, 1.0, strand > 0.5 || vein > 0.5 || part > 0.5 || t < 0.05 );
		let tone = wv.y * 0.5 + 0.5;
		// a filled-in (distant) fan is darker: holes let the background through
		let col = mix( c1 * mix( 0.8, 1.1, tone ), c2, vein * 0.35 );
		fanAlbedo = mix( col, vec3f( dot( col, vec3f( 0.3, 0.5, 0.2 ) ) ), resolve * 0.45 ) * mix( 1.0, 0.7, resolve );

	} else {

		// plume: pinnules angled toward the branch tip on both sides of the rachis, of
		// uneven length; filled in where they can't be resolved
		let a = abs( part );
		let stem = part > 3.0;
		let k = t * 150.0 - a * 2.4 + rnd * 5.0;
		let lines = fract( k );
		let reach = 0.55 + fract( floor( k ) * 0.618 + rnd ) * 0.45;
		let pin = lines < 0.32 && a < reach;
		let resolve = smoothstep( 0.3, 1.0, px / ( sc * 0.0045 ) );
		let edge = a < mix( 1.0, 0.75, resolve );
		let solid = stem || a < 0.07 || pin || ( dither < resolve && edge );
		mask = select( 0.0, 1.0, solid );
		fanAlbedo = mix( c1, c2, a * 0.5 ) * mix( 0.8, 1.1, rnd ) * mix( 1.0, 0.8, resolve );

	}

    if (mask < 0.5) { discard; }
    return lit(fanAlbedo, N, fanAlbedo * (sat(dot(-N, frame.sun.xyz))*0.4+0.05), 1.0);
}
