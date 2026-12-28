// r_tidewaterUnderwaterTonemap: the curve of r_tonemap (post.slang aces_fitted) on the view under water.
// It runs in the composite, in float, so it needs neither r_hdr nor r_tonemap.
float3 twUnderwaterTonemap( float3 c ) {
	let x = max( c, (float3)(0.0) );
	return saturate( ( x * ( x * 2.51 + 0.03 ) ) / ( x * ( x * 2.43 + 0.59 ) + 0.14 ) );
}
