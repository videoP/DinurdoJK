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
float4 ponlaiHazeTap( float3 texel, float block, SamplerState linearSampler ) {
	let size = float3( twPonlaiHazeParams.grid.x, PONLAI_HAZE_ROWS * 4.0, twPonlaiHazeParams.grid.z );
	let y = clamp( texel.y - PONLAI_HAZE_FIRST_ROW, 0.5, PONLAI_HAZE_ROWS - 0.5 ) + block * PONLAI_HAZE_ROWS;
	return twPonlaiHaze.SampleLevel( linearSampler, float3( texel.x, y, texel.z ) / size, 0.0 );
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
float3 ponlaiHazeLight( float3 dir, float reach, SamplerState linearSampler ) {
	var sum = float3( 0.0 );
	for ( int i = 0; i < 8; i ++ ) {
		let angle = ( float( i ) - 3.5 ) * 0.1745329;
		let c = cos( angle );
		let s = sin( angle );
		let at = ponlaiHazeAt( float3( dir.x * c - dir.z * s, dir.y, dir.x * s + dir.z * c ), reach );
		sum += ponlaiHazeTap( at.xyz * twPonlaiHazeParams.grid.xyz, at.w, linearSampler ).rgb;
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
float3 ponlaiSeaHaze( float3 colour, float3 dir, float reach, float originY, float envIntensity, SamplerState linearSampler ) {
	let P = twPonlaiHazeParams;
	let block = abs( dir.x ) > abs( dir.z ) ? ( dir.x > 0.0 ? 0 : 1 ) : ( dir.z > 0.0 ? 2 : 3 );
	let forward = max( - mul( float4( dir, 0.0 ), P.view[ block ] ).z, 1e-4 );
	let at = min( reach * forward, P.grid.w );
	let lit = ponlaiHazeLight( dir, reach, linearSampler ) * P.layer.w * envIntensity;
	let along = reach * ponlaiMeanExtinction( originY, originY + dir.y * reach, P.layer.xyz, P.ground.xyz );
	let exact = ponlaiOpacity( along );
	let held = ponlaiOpacity( along * ponlaiSliceDepth( ceil( ponlaiSliceCoordinate( at ) ) ) / max( at, 1e-6 ) );
	let opacity = P.switches.z > 0.5 ? exact : held;
	return lerp( colour, lit, opacity );
}
