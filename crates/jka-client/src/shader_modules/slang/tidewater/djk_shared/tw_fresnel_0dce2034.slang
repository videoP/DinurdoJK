#ifndef TW_SHARED_0DCE2034B7D3
#define TW_SHARED_0DCE2034B7D3
// ---- waterFresnel

float fresnelDielectric( float cosI, float eta ) {
	let c = clamp( cosI, 0.0, 1.0 );
	let g2 = eta * eta - 1.0 + c * c;
	let tir = g2 < 0.0;
	let g = sqrt( max( g2, 0.0 ) );
	let a = ( g - c ) / ( g + c );
	let b = ( c * ( g + c ) - 1.0 ) / ( c * ( g - c ) + 1.0 );
	return twSelect( 0.5 * ( a * a ) * ( b * b + 1.0 ), 1.0, tir );
}

float waterPhaseHG( float cosT, float g ) {
	let g2 = g * g;
	return ( ( 1.0 - g2 ) / ( 4.0 * PI ) ) / pow( max( 1.0 + g2 - cosT * 2.0 * g, 1e-4 ), 1.5 );
}

float3 viewPositionFromViewZ( float2 uv, float viewZ ) {
	let ndc = float2( uv.x * 2.0 - 1.0, ( 1.0 - uv.y ) * 2.0 - 1.0 );
	let p00 = frame.proj[ 0 ][ 0 ];
	let p11 = frame.proj[ 1 ][ 1 ];
	return float3( ndc.x / p00, ndc.y / p11, -1.0 ) * ( - viewZ );
}
#endif
