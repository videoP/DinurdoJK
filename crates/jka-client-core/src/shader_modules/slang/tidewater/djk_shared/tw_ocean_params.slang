#ifndef TW_OCEAN_PARAMS_TYPE
#define TW_OCEAN_PARAMS_TYPE
struct OceanParams {
	float4 sizes[4]; // x tile (m), yz whole cells the wind has carried the foam (FFT columns)
	float4 cuts[4];
	float4 sysA[2];
	float4 sysB[2];
	float choppiness;
	float foamBias;
	float foamGain;
	float foamDecay;
	float foamAdd;
	float time;
	float depth;
	uint seed;
	// DinurdoJK, a jaPRO map sea (spectrum.rs `Sailing`; all zero without one):
	// x on, y the wave tiles' weight (slosh), z their choppiness, w the swell's phase now (radians)
	float4 sailing;
	// the analytic swell: xy heading, z amplitude (m), w wave number (1/m)
	float4 sailingSwell;
	// x the swell's horizontal over its vertical motion
	float4 sailingSwell2;
};
#endif
