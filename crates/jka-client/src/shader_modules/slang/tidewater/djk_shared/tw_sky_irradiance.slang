#ifndef TW_SKY_IRRADIANCE
#define TW_SKY_IRRADIANCE
// naval_sky::EnvironmentUniforms (80 bytes, std140).
struct TwSkyEnvironment {
	float2 texelSize;
	float maxMip;
	float generation;
	float3 lightDirection;
	float lightIntensity;
	float3 lightColor;
	float night;
	float3 sunDirection;
	float moonPhase;
	float3 moonDirection;
	float moonIllumination;
};

// Same sample as env_irradiance(+Y) / PI (three CubeUV, roughness 1).
// Face +Y = 1, mip = -2, min tile = 16, extra blur index = 6.
// The sample is at the centre of the prefiltered tile, not the raw sky zenith.
float3 twSampleUpSky(Texture2D<float4> atlas, SamplerState linearClamp,
                    float2 texelSize, float maxMip, float intensity) {
    let faceSize = 16.0;
    let filterIndex = 6.0;
    let uv = float2(faceSize * 1.5 + filterIndex * 3.0 * faceSize,
                    4.0 * (exp2(maxMip) - faceSize) + faceSize * 0.5) * texelSize;
    return atlas.SampleLevel(linearClamp, uv, 0.0).rgb * intensity;
}
#endif
