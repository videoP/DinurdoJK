#ifndef TW_SHARED_71BFF362A677
#define TW_SHARED_71BFF362A677
// ---- underwater
#include "tw_shore_field.slang"

struct UnderwaterLongWaves { float height; float2 slope; float foam;};

// long waves at xz: height, slope and foam from the coarse FFT cascades and the shore waves
// texel: the bake's texel size (m); the cascades are read no finer than it (level >= 2)
UnderwaterLongWaves underwaterLongWaves( float2 xz, float texel ) {
	let seaDepth = 50.0;
	var h = 0.0;
	var slope = (float2)(0.0);
	for ( var c = 0; c < 3; c++ ) {
		let uv = xz / ocean.sizes[ c ].x;
		let att = waterSurfaceCascadeAttenuation( c, seaDepth );
		let lvl = max( 2.0, log2( texel * 256.0 / ocean.sizes[ c ].x ) );
		h += oceanDisplacement.SampleLevel( smpLinearRepeat, float3(uv, float(c)), lvl ).y * att;
		if ( c < 2 ) {
			let d = oceanDerivatives.SampleLevel( smpLinearRepeat, float3(uv, float(c)), lvl );
			slope += float2( d.x, d.y ) * att;
		}
	}

	let beach = shoreAt(xz);
	var foam = 0.0;
	if (beach.z > 0.) foam = saturate(uSweFoam.SampleLevel(smpLinearClamp,sweUV(xz),0).r)*beach.z;
	h = shoreHeight(beach,h);
	slope *= shoreFFTWeight(beach);
	if (beach.y < 0.999 || abs(beach.x) > 0.001) { slope += shoreSlope(xz); }


	// waves only exist over water: none over dry land

	UnderwaterLongWaves o = {};
	o.height = frame.seaLevel + h;
	o.slope = slope;
	o.foam = foam;
	return o;
}

float3 underwaterSigT(  ) { return frame.waterAbsorption + frame.waterScattering; }

// mean water level from the two longest FFT cascades (one texture binding)
float underwaterMeanLevel( float2 xz ) {
	var h = 0.0;
	for ( var c = 0; c < 2; c++ ) {
		h += oceanDisplacement.SampleLevel( smpLinearRepeat, float3(xz / ocean.sizes[ c ].x, float(c)), 3.0 ).y;
	}

	let beach = shoreAt(xz);
	return frame.seaLevel + shoreHeight(beach,h);
}
#endif
