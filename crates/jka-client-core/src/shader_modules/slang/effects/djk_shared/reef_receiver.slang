// Same full underwater lighting implementation as the BSP receiver, not the
// attenuation-only model variant. Bind the existing receiver at set 1.
namespace reef_tw {
#define TW_UNDERWATER_LIGHTING 2
#define TW_HOST_SET 1
#define TW_HOST_UNIFORM 7
#define TW_HOST_LIGHTS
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
[[vk::binding(11, 1)]] Texture2D<float4> fishShadowMap;
[[vk::binding(12, 1)]] Texture2D<float4> coralShadowMap;
#include "tidewater_shared/tw_receiver_host.slang"
// The water's light on something that stands still (the corals). Everything that varies slowly across a
// colony is found per vertex: the light maps, the refraction, the attenuation. The pixels only read the
// caustic textures. The same terms as hookDirectModulation and hookAmbientModulation.
struct StillLight {
    float4 at;     // where the light entered the water (x, z, metres), depth under the waves (0 = dry), foam
    float4 direct; // sunlight left at this depth, the caustics' gust factor
    float3 ambient;
};
StillLight stillLight(float3 p) {
    StillLight o;
    o.at = float4(0.0); o.direct = float4(1.0); o.ambient = float3(1.0);
    if (!eligible(p)) { return o; }
    let f = twFrame();
    let P = positionMetres(p);
    let map = uwMapLookup(P.xz, true);
    let d = max(map.height - P.y, 0.0);
    let sigT = f.waterAbsorption + f.waterScattering;
    let flat = refract(-f.sunDir, float3(0.0, 1.0, 0.0), 1.0 / 1.333);
    let Ls = refract(-f.sunDir, normalize(float3(-map.slope.x, 1.0, -map.slope.y)), 1.0 / 1.333);
    o.at = float4(P.xz - Ls.xz * (d / max(-Ls.y, 0.15)), d, map.foam);
    o.direct = float4(exp(-sigT * d / max(-flat.y, 0.15)), map.detailK);
    o.ambient = ambient(p, float3(0.0, 1.0, 0.0));
    return o;
}
// far: drawn small, where the colour fringe of the caustics cannot be seen.
// shade: lifeShade, already in the result. The ambient light takes it too, as the seabed's lightmap does.
float3 stillDirect(StillLight light, float3 p, bool far, out float shade) {
    let d = light.at.z;
    shade = 1.0;
    if (d <= 0.0) { return float3(1.0); }
    let P = positionMetres(p);
    let gdx = lightDPdx.xz;
    let gdy = lightDPdy.xz;
    let mono = far || causticsFringeHidden(d, gdx, gdy);
    let caustic = _causticsAt(light.at.xy, P.xz - light.at.xy, d, -1.0, light.at.w, true, gdx, gdy, true, mono, false, light.direct.w);
    shade = lifeShade(P);
    return lerp(float3(1.0), light.direct.rgb * caustic, smoothstep(0.0, 0.08, d)) * shade;
}
#undef TW_HOST_LIGHTS
#undef TW_HOST_UNIFORM
#undef TW_HOST_SET
#undef TW_UNDERWATER_LIGHTING
}
// Derivatives must be prepared before material branches and alpha discard.
void reefPrepare(float3 p) { if (reef_tw::twParams.plane.z != 0.0) reef_tw::twSetUnderwaterDerivatives(reef_tw::positionMetres(p)); }
float3 reefDirect(float3 p,float3 n) { return reef_tw::direct(p,n); }
float3 reefAmbient(float3 p,float3 n) { return reef_tw::ambient(p,n); }
