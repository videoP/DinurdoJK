#ifndef TW_OCEAN_PARAMS_TYPE
#define TW_OCEAN_PARAMS_TYPE
struct OceanParams {
	float4 sizes[4];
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
};
#endif
