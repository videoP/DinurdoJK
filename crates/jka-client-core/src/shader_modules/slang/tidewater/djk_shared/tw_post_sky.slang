#ifndef TW_POST_SKY
#define TW_POST_SKY
#include "tw_sky_irradiance.slang"
// Each entry point binds the same selected atlas and EnvironmentUniforms as the sea.
float3 twPostSkyIrradiance() {
    if (frame.ponlaiSea.w /* host sky_atlas_valid */ < 0.5) { return frame.skyIrradiance; }
    return max(twSampleUpSky(twPostSkyAtlas, smpLinearClamp,
                           twPostSkyEnv.texelSize, twPostSkyEnv.maxMip, frame.envIntensity), (float3)(0.0));
}
#endif
