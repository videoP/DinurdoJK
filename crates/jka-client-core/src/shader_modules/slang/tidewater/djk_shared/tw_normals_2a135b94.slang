#ifndef TW_SHARED_2A135B942261
#define TW_SHARED_2A135B942261
// ---- normals

// orthonormal basis around n (Frisvad / Duff et al.)
float3x3 basis( float3 n ) {
	let s = twSelect( -1.0, 1.0, n.z >= 0.0 );
	let a = -1.0 / ( s + n.z );
	let b = n.x * n.y * a;
	let t = float3( 1.0 + s * n.x * n.x * a, s * b, -s * n.x );
	let bt = float3( b, s + n.y * n.y * a, -n.y );
	return float3x3( t, bt, n );
}

// Perturb a world-space normal by a height field sampled with screen-space derivatives
// (Mikkelsen, "Bump Mapping Unparametrized Surfaces"; TSL perturbNormal equivalent).
// dhdx / dhdy: dpdx / dpdy of the height (in metres) at this pixel.
float3 perturbNormalByHeight( float3 P, float3 N, float dhdx, float dhdy, float strength ) {
	let dPdx = ddx( P );
	let dPdy = ddy( P );
	let r1 = cross( dPdy, N );
	let r2 = cross( N, dPdx );
	let det = dot( dPdx, r1 );
	let grad = sign( det ) * ( dhdx * r1 + dhdy * r2 ) * strength;
	return normalize( abs( det ) * N - grad );
}

// tangent-space normal map sample (xy in -1..1) applied with a derivative-based TBN
float3 perturbNormalByMap( float3 P, float3 N, float2 uv, float3 mapN ) {
	let dp1 = ddx( P ); let dp2 = ddy( P );
	let duv1 = ddx( uv ); let duv2 = ddy( uv );
	let dp2perp = cross( dp2, N ); let dp1perp = cross( N, dp1 );
	let T = dp2perp * duv1.x + dp1perp * duv2.x;
	let B = dp2perp * duv1.y + dp1perp * duv2.y;
	let invmax = rsqrt( max( max( dot( T, T ), dot( B, B ) ), 1e-20 ) );
	return normalize( mul( mapN, float3x3( T * invmax, B * invmax, N ) ) );
}
#endif
