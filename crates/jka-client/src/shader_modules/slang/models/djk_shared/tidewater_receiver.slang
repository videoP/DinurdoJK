#ifndef DJK_ENABLE_TIDEWATER_LIGHTING
#define DJK_ENABLE_TIDEWATER_LIGHTING 0
#endif
static const bool ENABLE_TIDEWATER_LIGHTING = DJK_ENABLE_TIDEWATER_LIGHTING;
namespace tw_receiver {
#define TW_UNDERWATER_LIGHTING 1
#define TW_HOST_SET 1
#define TW_HOST_UNIFORM 22
[[vk::binding(15, 1)]] Texture2D<float4> uwWaves0;
[[vk::binding(16, 1)]] Texture2D<float4> uwLevel0;
[[vk::binding(17, 1)]] Texture2D<float4> uwWaves1;
[[vk::binding(18, 1)]] Texture2D<float4> uwLevel1;
[[vk::binding(19, 1)]] Texture2D<float4> seaDetailNoise;
[[vk::binding(20, 1)]] Texture2D<float4> causticsFineTex;
[[vk::binding(21, 1)]] Texture2D<float4> causticsBroadTex;
[[vk::binding(23, 1)]] SamplerState smpLinearRepeat;
[[vk::binding(24, 1)]] SamplerState smpLinearClamp;
[[vk::binding(25, 1)]] SamplerState smpAnisoRepeat;
#include "tidewater_shared/tw_receiver_host.slang"
#undef TW_HOST_UNIFORM
#undef TW_HOST_SET
#undef TW_UNDERWATER_LIGHTING
}

static bool twModelExcluded = true;
static float2 twModelPixel = float2(0.0);
float3 twModelDirect(float3 p, float3 n) { if (!ENABLE_TIDEWATER_LIGHTING || twModelExcluded) return float3(1.0); return tw_receiver::direct(p,n); }
float3 twModelAmbient(float3 p, float3 n) { if (!ENABLE_TIDEWATER_LIGHTING || twModelExcluded) return float3(1.0); return tw_receiver::ambient(p,n); }
float3 twModelShadow(float3 p,float3 n) { if (!ENABLE_TIDEWATER_LIGHTING || twModelExcluded) return p; return tw_receiver::shadowPosition(p,n,twModelPixel); }
