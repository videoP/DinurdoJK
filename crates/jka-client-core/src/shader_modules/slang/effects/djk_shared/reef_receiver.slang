// Same full underwater lighting implementation as the BSP receiver, not the
// attenuation-only model variant. Bind the existing receiver at set 1.
namespace reef_tw {
#define TW_UNDERWATER_LIGHTING 2
#define TW_HOST_SET 1
#define TW_HOST_UNIFORM 7
[[vk::binding(0, 1)]] Texture2D<float4> uwWaves0;
[[vk::binding(1, 1)]] Texture2D<float4> uwLevel0;
[[vk::binding(2, 1)]] Texture2D<float4> uwWaves1;
[[vk::binding(3, 1)]] Texture2D<float4> uwLevel1;
[[vk::binding(4, 1)]] Texture2D<float4> seaDetailNoise;
[[vk::binding(5, 1)]] Texture2D<float4> causticsFineTex;
[[vk::binding(6, 1)]] Texture2D<float4> causticsBroadTex;
[[vk::binding(8, 1)]] SamplerState smpLinearRepeat;
[[vk::binding(9, 1)]] SamplerState smpLinearClamp;
[[vk::binding(10, 1)]] SamplerState smpAnisoRepeat;
#include "tidewater_shared/tw_receiver_host.slang"
#undef TW_HOST_UNIFORM
#undef TW_HOST_SET
#undef TW_UNDERWATER_LIGHTING
}
// Derivatives must be prepared before material branches and alpha discard.
void reefPrepare(float3 p) { if (reef_tw::twParams.plane.z != 0.0) reef_tw::twSetUnderwaterDerivatives(reef_tw::positionMetres(p)); }
float3 reefDirect(float3 p,float3 n) { return reef_tw::direct(p,n); }
float3 reefAmbient(float3 p,float3 n) { return reef_tw::ambient(p,n); }
