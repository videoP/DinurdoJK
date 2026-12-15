#ifndef TW_SHARED_79C9411966FF
#define TW_SHARED_79C9411966FF
// ---- ocean

static const int OCEAN_CASCADES = 4;
static const float OCEAN_FFT_SIZE = 256.0;

// Sample all cascades' displacement at world xz (explicit mip level).
float3 oceanSampleDisplacement( float2 xz, float level ) {
	var sum = (float3)(0.0);
	for ( var c = 0; c < OCEAN_CASCADES; c++ ) {
		sum += oceanDisplacement.SampleLevel( smpLinearRepeat, float3(xz / ocean.sizes[ c ].x, float(c)), level ).xyz;
	}
	return sum;
}

// ... with a weight per cascade
float3 oceanSampleDisplacementWeighted( float2 xz, float level, float4 w ) {
	var sum = (float3)(0.0);
	for ( var c = 0; c < OCEAN_CASCADES; c++ ) {
		sum += oceanDisplacement.SampleLevel( smpLinearRepeat, float3(xz / ocean.sizes[ c ].x, float(c)), level ).xyz * w[ c ];
	}
	return sum;
}
#endif
