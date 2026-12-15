#ifndef TW_CLIENT_INTERFACE
#define TW_CLIENT_INTERFACE
// Implement in DinurdoJK; these are intentionally declarations, not sky/shadow approximations.
float3 skyReflectionRadiance(float3 dir);
float3 skyRadianceWithClouds(float3 dir, bool withSun);
float sunShadow(float3 P, float3 N, float2 pixel);
float3 twSubmergedSceneColor(float2 uv);
float3 postSceneSample(float2 uv);
float postDepthLoad(float2 uv, int which);
// DinurdoJK: frame.skyIrradiance (E / PI) and frame.horizonColor come from the client sky.
float3 twSkyIrradiance();
float3 twHorizonColor();
#endif
