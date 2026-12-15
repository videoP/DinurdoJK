// Shared host shim for BSP and models. The caller defines TW_UNDERWATER_LIGHTING
// and declares the seven textures, three samplers and twParams in this namespace.
struct TidewaterHookParams {
    float4 plane, sun_dir, absorption, scattering, bounds, flags;
    float4 map_origins, map_reach, sea_detail0, sea_detail1, caustic, wind_time;
};
[[vk::binding(TW_HOST_UNIFORM, TW_HOST_SET)]] ConstantBuffer<TidewaterHookParams> twParams;
// Field access shims: no additional constant buffers. All 12 lanes are 16-byte aligned.
struct HookFrame {
    float seaLevel;
    float3 sunDir, waterAbsorption, waterScattering;
    uint frameIndex;
    float time, windSpeed;
    float2 windDir;
};
struct UwMapParams { float2 origin0, origin1; float reach; };
struct SeaDetailParams { float2 offset; float gustAmount, slickAmount, streakAmount; };
struct CausticsParams { float strength; };
HookFrame twFrame() {
    HookFrame f;
    f.seaLevel = 0.0; f.sunDir = twParams.sun_dir.xyz;
    f.waterAbsorption = twParams.absorption.xyz; f.waterScattering = twParams.scattering.xyz;
    f.frameIndex = uint(twParams.plane.w); f.time = twParams.wind_time.w;
    f.windSpeed = twParams.wind_time.z; f.windDir = twParams.wind_time.xy;
    return f;
}
UwMapParams twMap() { UwMapParams p; p.origin0=twParams.map_origins.xy; p.origin1=twParams.map_origins.zw; p.reach=twParams.map_reach.x; return p; }
SeaDetailParams twDetail() { SeaDetailParams p; p.offset=twParams.sea_detail0.xy; p.gustAmount=twParams.sea_detail0.z; p.slickAmount=twParams.sea_detail0.w; p.streakAmount=twParams.sea_detail1.x; return p; }
CausticsParams twCaustics() { CausticsParams p; p.strength=twParams.caustic.x; return p; }
#define frame twFrame()
#define uwMapParams twMap()
#define seaDetailParams twDetail()
#define caustics twCaustics()
#define TW_HOOK_HOST_BINDINGS
#include "tw_underwater_lighting.slang"
#undef TW_HOOK_HOST_BINDINGS
#undef frame
#undef uwMapParams
#undef seaDetailParams
#undef caustics
float3 positionMetres(float3 p) { return (p - float3(0.0, twParams.plane.x, 0.0)) / (twParams.plane.y > 0.0 ? twParams.plane.y : 1.0); }
bool eligible(float3 p) {
    if (twParams.plane.z == 0.0) return false;
    if (p.y >= twParams.plane.x + twParams.map_reach.x * twParams.plane.y) return false;
    if (twParams.flags.x == 1.0 && (any(p.xz < twParams.bounds.xy) || any(p.xz > twParams.bounds.zw))) return false;
    return true;
}
float3 direct(float3 p, float3 n) {
    if (!eligible(p)) return float3(1.0);
    return hookDirectModulation(positionMetres(p), n);
}
float3 ambient(float3 p, float3 n) {
    if (!eligible(p)) return float3(1.0);
    return hookAmbientModulation(positionMetres(p), n);
}
float3 shadowPosition(float3 p, float3 n, float2 pixel) {
    if (!eligible(p)) return p;
    return hookShadowPosition(positionMetres(p), n, pixel) * twParams.plane.y + float3(0.0, twParams.plane.x, 0.0);
}
