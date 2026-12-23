#ifndef TW_SHARED_FAF26CDD2DAC
#define TW_SHARED_FAF26CDD2DAC
// ---- waterQueryHeight
#include "tw_shore_field.slang"

float3 waterQueryDispAt( float2 x0, float depth ) {
	var d = (float3)(0.0);
	d += oceanDisplacement.SampleLevel( smpLinearRepeat, float3(x0 / ocean.sizes[ 0 ].x, float(0)), 0.0 ).xyz * waterSurfaceCascadeAttenuation( 0, depth );
	d += oceanDisplacement.SampleLevel( smpLinearRepeat, float3(x0 / ocean.sizes[ 1 ].x, float(1)), 0.0 ).xyz * waterSurfaceCascadeAttenuation( 1, depth );
	d += oceanDisplacement.SampleLevel( smpLinearRepeat, float3(x0 / ocean.sizes[ 2 ].x, float(2)), 0.0 ).xyz * waterSurfaceCascadeAttenuation( 2, depth );
	d += oceanDisplacement.SampleLevel( smpLinearRepeat, float3(x0 / ocean.sizes[ 3 ].x, float(3)), 2.0 ).xyz * waterSurfaceCascadeAttenuation( 3, depth );

	d *= waterSurface.amplitude;
	shoreDisplacement(x0,d);

	return d;
}

float waterQueryHeightAtXZ( float2 p ) {
	let depth = 500.0;
	var x0 = p;
	for ( var i = 0; i < 2; i++ ) {
		x0 = p - waterQueryDispAt( x0, depth ).xz;
	}
	return frame.seaLevel + waterQueryDispAt( x0, depth ).y;
}
#endif
