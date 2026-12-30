#ifndef DJK_ENABLE_TIDEWATER_LIGHTING
#define DJK_ENABLE_TIDEWATER_LIGHTING false
#endif
static const bool ENABLE_TIDEWATER_LIGHTING = DJK_ENABLE_TIDEWATER_LIGHTING;
// Tidewater's receiver, or the caustics of any other water (water_caustics.slang), changes the direct light.
static const bool ENABLE_WATER_DIRECT = ENABLE_TIDEWATER_LIGHTING || ENABLE_WATER_CAUSTICS;
namespace tw_receiver {
#define TW_UNDERWATER_LIGHTING 2
#define TW_HOST_SET 3
#define TW_HOST_UNIFORM 28
[[vk::binding(21, 3)]] Texture2D<float4> uwWaves0;
[[vk::binding(22, 3)]] Texture2D<float4> uwLevel0;
[[vk::binding(23, 3)]] Texture2D<float4> uwWaves1;
[[vk::binding(24, 3)]] Texture2D<float4> uwLevel1;
[[vk::binding(25, 3)]] Texture2D<float4> seaDetailNoise;
[[vk::binding(26, 3)]] Texture2D<float4> causticsFineTex;
[[vk::binding(27, 3)]] Texture2D<float4> causticsBroadTex;
[[vk::binding(29, 3)]] SamplerState smpLinearRepeat;
[[vk::binding(30, 3)]] SamplerState smpLinearClamp;
[[vk::binding(31, 3)]] SamplerState smpAnisoRepeat;
[[vk::binding(39, 3)]] Texture2D<float4> fishShadowMap;
[[vk::binding(40, 3)]] Texture2D<float4> coralShadowMap;
#include "tidewater_shared/tw_receiver_host.slang"
#undef TW_HOST_UNIFORM
#undef TW_HOST_SET
#undef TW_UNDERWATER_LIGHTING
}
void twPrepare(float3 p) { water_caustic_prepare(p); if (ENABLE_TIDEWATER_LIGHTING) tw_receiver::twSetUnderwaterDerivatives(tw_receiver::positionMetres(p)); }
float3 twDirect(float3 p,float3 n) { if (!ENABLE_TIDEWATER_LIGHTING) return float3(water_caustic_bed(p,n)); return tw_receiver::direct(p,n); }
float3 twAmbient(float3 p,float3 n) { if (!ENABLE_TIDEWATER_LIGHTING) return float3(1.0); return tw_receiver::ambient(p,n); }
float3 twLamp(float3 p,float3 n) { if (!ENABLE_TIDEWATER_LIGHTING) return float3(0.0); return tw_receiver::lamp(p,n); }
float3 twShadow(float3 p,float3 n,float2 pixel) { if (!ENABLE_TIDEWATER_LIGHTING) return p; return tw_receiver::shadowPosition(p,n,pixel); }
