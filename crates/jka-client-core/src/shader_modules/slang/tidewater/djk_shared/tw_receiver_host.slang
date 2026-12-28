// Shared host shim for BSP and models. The caller defines TW_UNDERWATER_LIGHTING
// and declares the eight textures, three samplers and twParams in this namespace.
struct TidewaterHookParams {
    float4 plane, sun_dir, absorption, scattering, bounds;
    float4 flags; // bounded, depth darkening (r_tidewaterDepthDarkening: scales the extinction, 1 the water's own)
    float4 map_origins, map_reach, sea_detail0, sea_detail1, caustic, wind_time;
    // The dive lamps in use come first (tw_dive_lamp.slang), positions in metres from the plane.
    float4 lamp_pos[4], lamp_dir[4], lamp_color[4];
    float4 fish_at, fish_slope, coral_at, coral_slope; // tw_fish_shadow.slang
#ifdef TW_HOST_LIGHTS
    // Runtime dynamic lights in use first: position (metres from the plane) and radius, RGB and radial exponent.
    float4 light_pos[8], light_color[8];
#endif
};
[[vk::binding(TW_HOST_UNIFORM, TW_HOST_SET)]] ConstantBuffer<TidewaterHookParams> twParams;
// Field access shims: no additional constant buffers. All lanes are 16-byte aligned.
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
    f.waterAbsorption = twParams.absorption.xyz * twParams.flags.y; f.waterScattering = twParams.scattering.xyz * twParams.flags.y;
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
#define TW_DEPTH_SHARE min(twParams.flags.y, 1.0)
#define TW_HOOK_HOST_BINDINGS
#include "tw_underwater_lighting.slang"
#include "tw_dive_lamp.slang"
#include "tw_fish_shadow.slang"
#undef TW_HOOK_HOST_BINDINGS
#undef TW_DEPTH_SHARE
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
// Sunlight left by the fish and corals above a point (metres). Scattered light fills the shadow: on plain
// lightmaps this factor carries the ambient light too.
float lifeShade(float3 at) {
#ifdef TW_HOST_LIGHTS
    let bias = 0.12; // corals are casters themselves, drawn into the map as their coarsest mesh
#else
    let bias = 0.04;
#endif
    let fish = twFishShadow(fishShadowMap, twParams.fish_at, twParams.fish_slope, at);
    let coral = twCoralShadow(coralShadowMap, twParams.coral_at, twParams.coral_slope, at, bias);
    return 1.0 - 0.75 * (1.0 - (1.0 - fish) * (1.0 - coral));
}
float3 direct(float3 p, float3 n) {
    if (!eligible(p)) return float3(1.0);
    let at = positionMetres(p);
    let shade = lifeShade(at);
#if TW_UNDERWATER_LIGHTING == 1
    // Without caustics the hook is the darkening alone.
    if (twParams.flags.y <= 0.0) return float3(shade);
#endif
    return hookDirectModulation(at, n) * shade;
}
float3 ambient(float3 p, float3 n) {
    if (twParams.flags.y <= 0.0) return float3(1.0);
    if (!eligible(p)) return float3(1.0);
    return hookAmbientModulation(positionMetres(p), n);
}
// Dive lamp light on a surface, and with TW_HOST_LIGHTS (corals, fish) the runtime dynamic lights; the caller
// multiplies by its albedo.
float3 lamp(float3 p, float3 n) {
#ifdef TW_HOST_LIGHTS
    if (twParams.lamp_pos[0].w <= 0.0 && twParams.light_pos[0].w <= 0.0) return float3(0.0);
#else
    if (twParams.lamp_pos[0].w <= 0.0) return float3(0.0);
#endif
    if (!eligible(p)) return float3(0.0);
    let at = positionMetres(p);
    let normal = normalize(n);
    let sigT = twParams.absorption.xyz + twParams.scattering.xyz;
    var sum = float3(0.0);
    for (var i = 0; i < 4; i++) {
        if (twParams.lamp_pos[i].w <= 0.0) { break; }
        sum += twDiveLamp(twParams.lamp_pos[i], twParams.lamp_dir[i], twParams.lamp_color[i], at, normal, sigT);
    }
#ifdef TW_HOST_LIGHTS
    // The world's falloffs (local_light_attenuation). As on the seabed, the water does not absorb the light's own leg.
    for (var j = 0; j < 8; j++) {
        let source = twParams.light_pos[j];
        if (source.w <= 0.0) { break; }
        let d = source.xyz - at;
        let d2 = dot(d, d);
        if (d2 >= source.w * source.w) { continue; }
        let r = sqrt(max(d2, 1e-6));
        let x = r / source.w;
        let tint = twParams.light_color[j];
        // No scalar select: slangc -O2 folds one into the colour, which is invalid SPIR-V 1.3.
        let radial = step(1e-4, tint.w);
        let fall = pow(max(1.0 - x * lerp(1.0, x, radial), 0.0), lerp(2.0, tint.w, radial));
        sum += tint.rgb * (fall * max(dot(normal, d / r), 0.0));
    }
#endif
    return sum;
}
float3 shadowPosition(float3 p, float3 n, float2 pixel) {
    if (!eligible(p)) return p;
    return hookShadowPosition(positionMetres(p), n, pixel) * twParams.plane.y + float3(0.0, twParams.plane.x, 0.0);
}
