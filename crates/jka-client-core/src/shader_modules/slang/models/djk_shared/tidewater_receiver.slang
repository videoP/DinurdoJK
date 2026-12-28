#ifndef DJK_ENABLE_TIDEWATER_LIGHTING
#define DJK_ENABLE_TIDEWATER_LIGHTING 0
#endif
static const bool ENABLE_TIDEWATER_LIGHTING = DJK_ENABLE_TIDEWATER_LIGHTING;
namespace tw_receiver {
#define TW_UNDERWATER_LIGHTING 1
#define TW_HOST_SET 4
#define TW_HOST_UNIFORM 22
[[vk::binding(15, 4)]] Texture2D<float4> uwWaves0;
[[vk::binding(16, 4)]] Texture2D<float4> uwLevel0;
[[vk::binding(17, 4)]] Texture2D<float4> uwWaves1;
[[vk::binding(18, 4)]] Texture2D<float4> uwLevel1;
[[vk::binding(19, 4)]] Texture2D<float4> seaDetailNoise;
[[vk::binding(20, 4)]] Texture2D<float4> causticsFineTex;
[[vk::binding(21, 4)]] Texture2D<float4> causticsBroadTex;
[[vk::binding(23, 4)]] SamplerState smpLinearRepeat;
[[vk::binding(24, 4)]] SamplerState smpLinearClamp;
[[vk::binding(25, 4)]] SamplerState smpAnisoRepeat;
[[vk::binding(31, 4)]] Texture2D<float4> fishShadowMap;
[[vk::binding(32, 4)]] Texture2D<float4> coralShadowMap;
#include "tidewater_shared/tw_receiver_host.slang"
#undef TW_HOST_UNIFORM
#undef TW_HOST_SET
#undef TW_UNDERWATER_LIGHTING
}

static bool twModelExcluded = true;
static float2 twModelPixel = float2(0.0);
float3 twModelDirect(float3 p, float3 n) { if (!ENABLE_TIDEWATER_LIGHTING || twModelExcluded) return float3(1.0); return tw_receiver::direct(p,n); }
float3 twModelAmbient(float3 p, float3 n) { if (!ENABLE_TIDEWATER_LIGHTING || twModelExcluded) return float3(1.0); return tw_receiver::ambient(p,n); }
float3 twModelLamp(float3 p, float3 n) { if (!ENABLE_TIDEWATER_LIGHTING || twModelExcluded) return float3(0.0); return tw_receiver::lamp(p,n); }
// Wet cloth is a water film in air: its darkening and shine end where the body is under water.
float twModelAboveWater(float3 p) {
    if (!ENABLE_TIDEWATER_LIGHTING || twModelExcluded) return 1.0;
    if (!tw_receiver::eligible(p)) return 1.0;
    let at = tw_receiver::positionMetres(p);
    return 1.0 - smoothstep(0.0, 0.1, tw_receiver::uwMapLookup(at.xz, false).mean - at.y);
}
float3 twModelShadow(float3 p,float3 n) { if (!ENABLE_TIDEWATER_LIGHTING || twModelExcluded) return p; return tw_receiver::shadowPosition(p,n,twModelPixel); }
