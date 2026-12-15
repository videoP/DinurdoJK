#ifndef TW_SHARED_BD4A27371E3F
#define TW_SHARED_BD4A27371E3F
// ---- color

float3 srgbToLinear( float3 c ) {
	return twSelect( pow( ( c + 0.055 ) / 1.055, (float3)(2.4) ), c / 12.92, c <= (float3)(0.04045) );
}
float3 linearToSrgb( float3 c ) {
	return twSelect( 1.055 * pow( c, (float3)(1.0 / 2.4) ) - 0.055, c * 12.92, c <= (float3)(0.0031308) );
}
#endif
