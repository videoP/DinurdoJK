#ifndef TW_CLIENT_DJK_WATER
#define TW_CLIENT_DJK_WATER
// DinurdoJK implementations of the Tidewater client interface for the water surface
// (tw_client_interface.slang). Tidewater's own sky (Hillaire atmosphere + clouds) is not
// ported: reflections and sky light come from the environment atlas the rest of the client's
// water already reads (Ponlai or Blue Water sky when active, else the map skybox baked into the
// same three.js PMREM / CubeUV layout). Sampling is the vendored naval_sky::environment port of
// three r185 PMREMUtils (vendor/blue-water-sea-and-sky/sky/shaders/environment.wgsl).

#include "tw_sky_irradiance.slang"

// Bound in the slots WP2 vacated (upstream sunShadowMap / shadowParams).
[[vk::binding(0, 1)]] Texture2D<float4> twEnvAtlas;
[[vk::binding(1, 1)]] ConstantBuffer<TwSkyEnvironment> twEnv;

// TW_SKY_LIGHT: twSkyIrradiance and twHorizonColor are the same for every pixel of a frame, so
// WaterSkyLight.slang evaluates them once, into the water query's results after its 64 slots
// (water_query.rs SKY_LIGHT_BYTES).
static const uint TW_SKY_LIGHT_SLOT = 64u;

#ifndef TW_NO_POOL_CLIP
// Pool footprint (Tidewater metres, xz min / max) for promoted water that is not open sea.
static const int TW_CUBE_PROBES = 12; // blue_water_gpu::lakes::MAX_CUBEMAP_PROBES
struct TwDjkClip {
	float4 bounds;
	float4 params; // x: 1 clip to bounds, 0 unbounded (open sea to the horizon)
	float4 wake; // x: extra CDLOD levels in the Fluid Ninja wake window (twNinjaMeshLevels), y: r_tidewaterNinjaWakeHeight, z: 1 r_underwaterReflections
	float4 rain; // origin in metres, inverse span, impact atlas layer (-1 off)
	float4 room; // the room light's minimum xz in metres and inverse span, 0 off
	float4 reflection; // x: planar capture of this pool, -1 none; y (r_waterReflections): 0 SSR march, 1 half-resolution trace, 2 planar, 3 the map shader's environment image (zw: its tcMod scale), 4 the pool's cubemaps
	float4 cubeBoxes[3 * TW_CUBE_PROBES]; // those cubemaps' probes and the boxes around them (minimum, maximum), metres, y over the water; the first w is their number
};
[[vk::binding(15, 1)]] ConstantBuffer<TwDjkClip> twDjkClip;
#ifndef TW_ROOM_LIGHT
#define TW_ROOM_LIGHT 1
#endif
#else
#define TW_ROOM_LIGHT 0
#endif

#if TW_ROOM_LIGHT
// The pool's light on a map without a sun (ocean/room_light.rs): rgb E / PI, a 1 where no sky reflects.
[[vk::binding(30, 1)]] Texture2D<float4> twRoomLight;
static float4 twRoomHere = (float4)(0.0);
bool twInRoom() { return twDjkClip.room.z > 0.0; }
// First thing in the fragment: the sky functions below then answer for its position.
void twRoomAt(float3 P) {
	if (twInRoom()) { twRoomHere = twRoomLight.SampleLevel(smpLinearClamp, (P.xz - twDjkClip.room.xy) * twDjkClip.room.zw, 0.0); }
}
#endif

static const float TW_CUBEUV_R0 = 1.0;
static const float TW_CUBEUV_M0 = -2.0;
static const float TW_CUBEUV_R1 = 0.8;
static const float TW_CUBEUV_M1 = -1.0;
static const float TW_CUBEUV_R4 = 0.4;
static const float TW_CUBEUV_M4 = 2.0;
static const float TW_CUBEUV_R5 = 0.305;
static const float TW_CUBEUV_M5 = 3.0;
static const float TW_CUBEUV_R6 = 0.21;
static const float TW_CUBEUV_M6 = 4.0;
static const float TW_CUBEUV_MIN_MIP_LEVEL = 4.0;
static const float TW_CUBEUV_MIN_TILE_SIZE = 16.0;

float twCubeUvFace(float3 direction) {
	float3 a = abs(direction);
	if (a.x > a.z) {
		if (a.x > a.y) { return direction.x > 0.0 ? 0.0 : 3.0; }
		return direction.y > 0.0 ? 1.0 : 4.0;
	}
	if (a.z > a.y) { return direction.z > 0.0 ? 2.0 : 5.0; }
	return direction.y > 0.0 ? 1.0 : 4.0;
}

float2 twCubeUvFaceUv(float3 direction, float face) {
	float2 uv;
	if (face == 0.0) { uv = float2(direction.z, direction.y) / abs(direction.x); }
	else if (face == 1.0) { uv = float2(-direction.x, -direction.z) / abs(direction.y); }
	else if (face == 2.0) { uv = float2(-direction.x, direction.y) / abs(direction.z); }
	else if (face == 3.0) { uv = float2(-direction.z, direction.y) / abs(direction.x); }
	else if (face == 4.0) { uv = float2(-direction.x, direction.z) / abs(direction.y); }
	else { uv = float2(direction.x, direction.y) / abs(direction.z); }
	return 0.5 * (uv + 1.0);
}

float twCubeUvRoughnessToMip(float roughness) {
	if (roughness >= TW_CUBEUV_R1) {
		return (TW_CUBEUV_R0 - roughness) * (TW_CUBEUV_M1 - TW_CUBEUV_M0) / (TW_CUBEUV_R0 - TW_CUBEUV_R1) + TW_CUBEUV_M0;
	} else if (roughness >= TW_CUBEUV_R4) {
		return (TW_CUBEUV_R1 - roughness) * (TW_CUBEUV_M4 - TW_CUBEUV_M1) / (TW_CUBEUV_R1 - TW_CUBEUV_R4) + TW_CUBEUV_M1;
	} else if (roughness >= TW_CUBEUV_R5) {
		return (TW_CUBEUV_R4 - roughness) * (TW_CUBEUV_M5 - TW_CUBEUV_M4) / (TW_CUBEUV_R4 - TW_CUBEUV_R5) + TW_CUBEUV_M4;
	} else if (roughness >= TW_CUBEUV_R6) {
		return (TW_CUBEUV_R5 - roughness) * (TW_CUBEUV_M6 - TW_CUBEUV_M5) / (TW_CUBEUV_R5 - TW_CUBEUV_R6) + TW_CUBEUV_M5;
	}
	return -2.0 * log2(1.16 * roughness);
}

float2 twCubeUvTexel(float3 direction, float mipIntIn, float maxMip) {
	float face = twCubeUvFace(direction);
	float filterInt = max(TW_CUBEUV_MIN_MIP_LEVEL - mipIntIn, 0.0);
	float mipInt = max(mipIntIn, TW_CUBEUV_MIN_MIP_LEVEL);
	float faceSize = exp2(mipInt);
	float2 uv = twCubeUvFaceUv(direction, face) * (faceSize - 2.0) + 1.0;
	if (face > 2.0) {
		uv.y += faceSize;
		face -= 3.0;
	}
	uv.x += face * faceSize;
	uv.x += filterInt * 3.0 * TW_CUBEUV_MIN_TILE_SIZE;
	uv.y += 4.0 * (exp2(maxMip) - faceSize);
	return uv;
}

float3 twCubeUvBilinear(float3 direction, float mipInt) {
	float2 uv = twCubeUvTexel(direction, mipInt, twEnv.maxMip) * twEnv.texelSize;
	return twEnvAtlas.SampleLevel(smpLinearClamp, uv, 0.0).rgb;
}

// naval_sky::environment::env_radiance
float3 twEnvRadianceAtMip(float3 direction, float mipIn);
float3 twEnvRadiance(float3 direction, float roughness) {
	return twEnvRadianceAtMip(direction, twCubeUvRoughnessToMip(roughness));
}

// The atlas at a CubeUV level (log2 of the face size; lower is blurrier), as env_radiance reads it.
float3 twEnvRadianceAtMip(float3 direction, float mipIn) {
#if TW_ROOM_LIGHT
	if (twRoomHere.a > 0.5) { return twRoomHere.rgb; }
#endif
	float mip = clamp(mipIn, TW_CUBEUV_M0, twEnv.maxMip);
	float mipF = frac(mip);
	float mipInt = floor(mip);
	// frame.envIntensity: atlas units to the scene domain (1).
	float3 color0 = twCubeUvBilinear(direction, mipInt) * frame.envIntensity;
	if (mipF == 0.0) { return color0; }
	float3 color1 = twCubeUvBilinear(direction, mipInt + 1.0) * frame.envIntensity;
	return lerp(color0, color1, mipF);
}

// Tidewater: water reflections (no moon disk; the atlas holds the sky as the client draws it).
float3 skyReflectionRadiance(float3 dir) {
	return twEnvRadiance(normalize(dir), 0.0);
}

// Tidewater: sky seen through Snell's window from below.
float3 skyRadianceWithClouds(float3 dir, bool withSun) {
	return twEnvRadiance(normalize(dir), 0.0);
}

// Tidewater's frame.skyIrradiance is E / PI of the sky dome (WaterMaterial comment): three's
// EnvironmentNode irradiance is the roughest level along the normal times PI.
float3 twSkyIrradiance() {
#if TW_ROOM_LIGHT
	if (twInRoom()) { return twRoomHere.rgb; }
#endif
#ifdef TW_SKY_LIGHT
	return waterQueryResults[TW_SKY_LIGHT_SLOT].xyz;
#else
	return twSampleUpSky(twEnvAtlas, smpLinearClamp, twEnv.texelSize, twEnv.maxMip, frame.envIntensity);
#endif
}

// Tidewater's frame.horizonColor: sky radiance at the horizon (upstream atmosphere readback),
// here the atlas at the horizon on the sun's azimuth, averaged with its opposite.
float3 twHorizonColor() {
#if TW_ROOM_LIGHT
	if (twRoomHere.a > 0.5) { return twRoomHere.rgb; }
#endif
#ifdef TW_SKY_LIGHT
	return waterQueryResults[TW_SKY_LIGHT_SLOT + 1u].xyz;
#else
	float2 s = frame.sunDir.xz;
	s = dot(s, s) > 1e-6 ? normalize(s) : float2(1.0, 0.0);
	float3 a = twEnvRadiance(float3(s.x, 0.02, s.y), 0.5);
	float3 b = twEnvRadiance(float3(-s.x, 0.02, -s.y), 0.5);
	return 0.5 * (a + b);
#endif
}

// Sun shadows on the water: the clouds' (upstream `sunLight *= cloudsShadow`). The client's cascades are
// not bound to this pass yet (upstream sunShadowPCF returns 1 outside every cascade too).
// Without tw_cloud_shadow.slang before this file (the haze composite) nothing here reads the sun's shadow.
float sunShadow(float3 P, float3 N, float2 pixel) {
#ifdef TW_CLOUD_SHADOW
	return twCloudShadow(P);
#else
	return 1.0;
#endif
}

#ifndef TW_NO_POOL_CLIP
bool twDjkClipped(float3 P) {
	if (twDjkClip.params.x < 0.5) { return false; }
	return any(P.xz < twDjkClip.bounds.xy) || any(P.xz > twDjkClip.bounds.zw);
}
#endif
#endif
