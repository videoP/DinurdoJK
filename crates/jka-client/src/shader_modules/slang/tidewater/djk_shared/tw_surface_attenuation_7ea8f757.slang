#ifndef TW_SHARED_7EA8F757E189
#define TW_SHARED_7EA8F757E189
// ---- waterSurfaceAttenuation

float waterSurfaceCascadeAttenuation( int c, float depth ) {
	float d0[4] = { 40.00000, 12.56000, 2.66400, 0.56800 };
	float floorAmt[4] = { 0.00000, 0.05000, 0.25000, 0.50000 };
	let a = smoothstep( 0.0, d0[ c ], depth );
	return lerp( floorAmt[ c ] * smoothstep( 0.0, 0.6, depth ), 1.0, a );
}
#endif
