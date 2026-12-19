#ifndef TW_FRAME_TYPE
#define TW_FRAME_TYPE
// Shared with the haze decoder: the extended sea uses depth = near * scale / clip.w.
static const float TW_HORIZON_CLIP_Z_SCALE = 0.001;
// Row-major: each row holds the corresponding upstream WGSL column.
struct Frame {
	float4x4 view;
	float4x4 proj;
	float4x4 viewProj;
	float4x4 invView;
	float4x4 invProj;
	float4x4 invViewProj;
	float4x4 viewProjNoJitter;
	float4x4 prevViewProjNoJitter;
	float3 cameraPos;
	float twNear;
	float3 prevCameraPos;
	float twFar;
	float2 resolution;
	float2 invResolution;
	float2 outputResolution;
	float2 jitter;
	float2 prevJitter;
	uint frameIndex;
	float time;
	float dt;
	float seaLevel;
	float shoreFullSea;
	float shoreLod; // DinurdoJK ShoreBreak LOD flags: 1 lip ribbon, 2 crest light column (r_tidewaterAB 8192/16384 clear them)
	float3 sunDir;
	float night;
	float3 sunColor;
	float exposure;
	float3 skyIrradiance;
	float cameraUnderwater;
	float3 horizonColor;
	float cameraWaterHeight;
	float3 waterAbsorption;
	float windSpeed;
	float3 waterScattering;
	float envIntensity;
	float2 windDir;
	float reversedDepth;
	float horizonDepth; // open-sea depth continuation enabled
	// DinurdoJK: x Ponlai sea shading, y Ponlai skyLift, z Ponlai keyChroma (1 sun, 0 moon key),
	// w unused.
	float4 ponlaiSea;
};
#endif
