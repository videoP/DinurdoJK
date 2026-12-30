#ifndef TW_SHARED_FAF26CDD2DAC
#define TW_SHARED_FAF26CDD2DAC
// ---- waterQueryHeight
#include "tw_shore_field.slang"
#include "tw_sailing_sea.slang"

float3 waterQueryDispAt( float2 x0, float depth ) {
	var d = (float3)(0.0);
	d += oceanDisplacementAt( oceanDisplacement, x0, 0, 0.0 ).xyz * waterSurfaceCascadeAttenuation( 0, depth );
	d += oceanDisplacementAt( oceanDisplacement, x0, 1, 0.0 ).xyz * waterSurfaceCascadeAttenuation( 1, depth );
	d += oceanDisplacementAt( oceanDisplacement, x0, 2, 0.0 ).xyz * waterSurfaceCascadeAttenuation( 2, depth );
	d += oceanDisplacementAt( oceanDisplacement, x0, 3, 2.0 ).xyz * waterSurfaceCascadeAttenuation( 3, depth );

	d *= waterSurface.amplitude;
	shoreDisplacement(x0,d);

	return d;
}

float waterQueryHeightAtXZ( float2 p ) {
	let depth = 500.0;
	var x0 = p;
	// A sailing map's sea is choppier: more steps to the grid point that moves onto p.
	let steps = oceanSailing() ? 5 : 2;
	for ( var i = 0; i < steps; i++ ) {
		x0 = p - waterQueryDispAt( x0, depth ).xz;
	}
	return frame.seaLevel + waterQueryDispAt( x0, depth ).y;
}
#endif
